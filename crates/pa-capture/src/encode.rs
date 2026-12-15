//! One encoder for every capture backend: crop the stride padding, scale
//! down to the width limit by area averaging, and write a JPEG.

use jpeg_encoder::{ColorType, Encoder};
use pa_core::{JPEG_QUALITY, Jpeg, MAX_CAPTURE_WIDTH};

use crate::CaptureError;

/// Byte order of a 4-byte pixel, as backends deliver it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    /// B, G, R, then padding or alpha (PipeWire BGRx/BGRA, X11 ZPixmap).
    Bgrx,
    /// R, G, B, then padding or alpha (PipeWire RGBx/RGBA, xcap).
    Rgbx,
}

/// A borrowed frame: `height` rows of `stride` bytes, 4 bytes per pixel.
#[derive(Debug, Clone, Copy)]
pub struct FrameRef<'a> {
    pub width: u32,
    pub height: u32,
    pub stride: usize,
    pub format: PixelFormat,
    pub data: &'a [u8],
}

/// Encodes `frame` as a JPEG at most [`MAX_CAPTURE_WIDTH`] pixels wide.
pub fn encode_frame(frame: FrameRef<'_>) -> Result<Jpeg, CaptureError> {
    let (width, height) = (frame.width as usize, frame.height as usize);
    let row_bytes = width.checked_mul(4).ok_or(CaptureError::BadFrame)?;
    let needed = frame
        .stride
        .checked_mul(height.saturating_sub(1))
        .and_then(|n| n.checked_add(row_bytes))
        .ok_or(CaptureError::BadFrame)?;
    if width == 0 || height == 0 || frame.stride < row_bytes || frame.data.len() < needed {
        return Err(CaptureError::BadFrame);
    }
    let (out_w, out_h) = scaled_size(frame.width, frame.height, MAX_CAPTURE_WIDTH);
    let rgb = scale_to_rgb(frame, out_w as usize, out_h as usize);
    let mut bytes = Vec::with_capacity(rgb.len() / 8);
    let to_u16 = |v: u32| u16::try_from(v).map_err(|_| CaptureError::BadFrame);
    Encoder::new(&mut bytes, JPEG_QUALITY)
        .encode(&rgb, to_u16(out_w)?, to_u16(out_h)?, ColorType::Rgb)
        .map_err(|e| CaptureError::Encode(e.to_string()))?;
    Ok(Jpeg::new(bytes, out_w, out_h))
}

/// The output size: unchanged when narrow enough, else `max_width` wide with
/// the aspect ratio kept.
pub fn scaled_size(width: u32, height: u32, max_width: u32) -> (u32, u32) {
    if width <= max_width {
        return (width, height);
    }
    let h = (u64::from(height) * u64::from(max_width) + u64::from(width) / 2) / u64::from(width);
    (max_width, h.max(1) as u32)
}

/// Area-averages the frame down to `out_w`×`out_h` RGB. Each output pixel is
/// the mean of the source pixels whose centres fall in its area, so text
/// stays readable instead of aliasing.
fn scale_to_rgb(frame: FrameRef<'_>, out_w: usize, out_h: usize) -> Vec<u8> {
    let (in_w, in_h) = (frame.width as usize, frame.height as usize);
    let (r, b) = match frame.format {
        PixelFormat::Bgrx => (2, 0),
        PixelFormat::Rgbx => (0, 2),
    };
    let spans = |out: usize, input: usize| -> Vec<(usize, usize)> {
        (0..out)
            .map(|i| {
                (
                    i * input / out,
                    ((i + 1) * input / out).max(i * input / out + 1),
                )
            })
            .collect()
    };
    let (cols, rows) = (spans(out_w, in_w), spans(out_h, in_h));
    let mut rgb = Vec::with_capacity(out_w * out_h * 3);
    let mut sums = vec![[0u32; 3]; out_w];
    for &(y0, y1) in &rows {
        sums.iter_mut().for_each(|s| *s = [0; 3]);
        for y in y0..y1 {
            let row = &frame.data[y * frame.stride..y * frame.stride + in_w * 4];
            for (sum, &(x0, x1)) in sums.iter_mut().zip(&cols) {
                for px in row[x0 * 4..x1 * 4].as_chunks::<4>().0 {
                    sum[0] += u32::from(px[r]);
                    sum[1] += u32::from(px[1]);
                    sum[2] += u32::from(px[b]);
                }
            }
        }
        for (sum, &(x0, x1)) in sums.iter().zip(&cols) {
            let n = ((x1 - x0) * (y1 - y0)) as u32;
            rgb.extend(sum.iter().map(|c| ((c + n / 2) / n) as u8));
        }
    }
    rgb
}
