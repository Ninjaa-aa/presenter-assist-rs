//! A small picture of the held capture for the card.

use eframe::egui::{Color32, ColorImage};
use pa_capture::encode::scaled_size;
use pa_core::Jpeg;

/// Thumbnail width in pixels.
pub const WIDTH: usize = 160;

/// Decodes `jpeg` at the smallest scale the decoder offers that is still at
/// least [`WIDTH`] wide, then samples it down to [`WIDTH`]. `None` if it
/// can't be decoded.
pub fn thumbnail(jpeg: &Jpeg) -> Option<ColorImage> {
    let mut decoder = jpeg_decoder::Decoder::new(jpeg.bytes());
    decoder.read_info().ok()?;
    let info = decoder.info()?;
    if info.width == 0 || info.height == 0 || info.pixel_format != jpeg_decoder::PixelFormat::RGB24
    {
        return None;
    }
    let (tw, th) = scaled_size(u32::from(info.width), u32::from(info.height), WIDTH as u32);
    let (w, h) = decoder.scale(tw as u16, th as u16).ok()?;
    let pixels = decoder.decode().ok()?;
    let (w, h, tw, th) = (usize::from(w), usize::from(h), tw as usize, th as usize);
    if pixels.len() < w * h * 3 {
        return None;
    }
    let image = (0..th)
        .flat_map(|y| (0..tw).map(move |x| (x * w / tw, y * h / th)))
        .map(|(x, y)| {
            let i = (y * w + x) * 3;
            Color32::from_rgb(pixels[i], pixels[i + 1], pixels[i + 2])
        })
        .collect();
    Some(ColorImage::new([tw, th], image))
}

#[cfg(test)]
mod tests {
    use pa_capture::{FrameRef, PixelFormat, encode_frame};

    use super::*;

    #[test]
    fn a_capture_shrinks_to_the_thumbnail_width_keeping_its_colour() {
        let (width, height) = (3072, 1920);
        // Solid orange in BGRX.
        let data: Vec<u8> = [0x20, 0x80, 0xf0, 0].repeat(width * height);
        let frame = FrameRef {
            width: width as u32,
            height: height as u32,
            stride: width * 4,
            format: PixelFormat::Bgrx,
            data: &data,
        };
        let jpeg = encode_frame(frame).unwrap();
        let image = thumbnail(&jpeg).unwrap();
        assert_eq!(image.resolution(), [WIDTH, 100]);
        let middle = image.pixels()[50 * WIDTH + WIDTH / 2];
        let near = |a: u8, b: u8| a.abs_diff(b) <= 8;
        assert!(
            near(middle.r(), 0xf0) && near(middle.g(), 0x80) && near(middle.b(), 0x20),
            "{middle:?}"
        );
    }
}
