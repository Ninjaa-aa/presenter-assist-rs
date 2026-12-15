#![allow(clippy::unwrap_used, clippy::expect_used)] // Test code: a panic is the failure report.

use pa_capture::encode::scaled_size;
use pa_capture::{CaptureError, FrameRef, PixelFormat, encode_frame};
use pa_core::MAX_CAPTURE_WIDTH;

/// A frame filled with one colour, with `pad` bytes of stride padding.
fn solid(
    width: u32,
    height: u32,
    pad: usize,
    format: PixelFormat,
    rgb: [u8; 3],
) -> (Vec<u8>, usize) {
    let stride = width as usize * 4 + pad;
    let px = match format {
        PixelFormat::Bgrx => [rgb[2], rgb[1], rgb[0], 0xff],
        PixelFormat::Rgbx => [rgb[0], rgb[1], rgb[2], 0xff],
    };
    let mut data = vec![0xAA; stride * height as usize];
    for row in data.chunks_mut(stride) {
        for chunk in row[..width as usize * 4].chunks_mut(4) {
            chunk.copy_from_slice(&px);
        }
    }
    (data, stride)
}

fn decode(bytes: &[u8]) -> (u16, u16, Vec<u8>) {
    let mut decoder = jpeg_decoder::Decoder::new(bytes);
    let pixels = decoder.decode().unwrap();
    let info = decoder.info().unwrap();
    (info.width, info.height, pixels)
}

#[test]
fn sizes() {
    assert_eq!(scaled_size(3072, 1920, 1568), (1568, 980));
    assert_eq!(scaled_size(1280, 800, 1568), (1280, 800));
    assert_eq!(scaled_size(1568, 10, 1568), (1568, 10));
    assert_eq!(scaled_size(100_000, 1, 1568), (1568, 1));
}

#[test]
fn padded_bgrx_keeps_its_colour_and_size() {
    let (data, stride) = solid(640, 400, 64, PixelFormat::Bgrx, [200, 40, 10]);
    let frame = FrameRef {
        width: 640,
        height: 400,
        stride,
        format: PixelFormat::Bgrx,
        data: &data,
    };
    let jpeg = encode_frame(frame, MAX_CAPTURE_WIDTH).unwrap();
    let (w, h, pixels) = decode(jpeg.bytes());
    assert_eq!((w, h), (640, 400));
    assert_eq!((jpeg.width, jpeg.height), (640, 400));
    let centre = (200 * 640 + 320) * 3;
    for (got, want) in pixels[centre..centre + 3].iter().zip([200u8, 40, 10]) {
        assert!(
            got.abs_diff(want) <= 6,
            "colour {got} vs {want}: padding must not leak in"
        );
    }
}

#[test]
fn hidpi_frame_is_scaled_to_the_limit() {
    let (data, stride) = solid(3072, 1920, 0, PixelFormat::Rgbx, [10, 120, 250]);
    let frame = FrameRef {
        width: 3072,
        height: 1920,
        stride,
        format: PixelFormat::Rgbx,
        data: &data,
    };
    let started = std::time::Instant::now();
    let jpeg = encode_frame(frame, MAX_CAPTURE_WIDTH).unwrap();
    eprintln!("3072x1920 encoded in {:?}", started.elapsed());
    let (w, h, pixels) = decode(jpeg.bytes());
    assert_eq!((w, h), (1568, 980));
    assert!(
        pixels[0].abs_diff(10) <= 6 && pixels[1].abs_diff(120) <= 6 && pixels[2].abs_diff(250) <= 6
    );
}

#[test]
fn short_or_bad_frames_are_errors_not_panics() {
    let data = vec![0; 100];
    for (width, height, stride) in [
        (10, 10, 40),
        (0, 10, 40),
        (10, 0, 40),
        (10, 1, 8),
        (u32::MAX, 1, 0),
    ] {
        let frame = FrameRef {
            width,
            height,
            stride,
            format: PixelFormat::Bgrx,
            data: &data,
        };
        assert!(
            matches!(
                encode_frame(frame, MAX_CAPTURE_WIDTH),
                Err(CaptureError::BadFrame)
            ),
            "{width}x{height}/{stride}"
        );
    }
}

#[test]
fn errors_read_like_the_electron_version() {
    assert_eq!(
        CaptureError::NotSetUp.to_string(),
        "Screen capture is not set up. Before you share your screen, run Presenter Assist once with --setup-capture."
    );
    assert_eq!(
        CaptureError::NoFrame.to_string(),
        "No picture came from the screen. Try again."
    );
}
