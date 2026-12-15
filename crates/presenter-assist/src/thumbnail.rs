//! A small picture of the held capture for the card.

use eframe::egui::{Color32, ColorImage};
use pa_core::Jpeg;

/// Thumbnail width in pixels.
pub const WIDTH: usize = 160;

/// Decodes `jpeg` and shrinks it to [`WIDTH`] pixels wide by sampling.
/// `None` if it can't be decoded.
pub fn thumbnail(jpeg: &Jpeg) -> Option<ColorImage> {
    let mut decoder = jpeg_decoder::Decoder::new(jpeg.bytes());
    let pixels = decoder.decode().ok()?;
    let info = decoder.info()?;
    let (w, h) = (usize::from(info.width), usize::from(info.height));
    if w == 0
        || h == 0
        || info.pixel_format != jpeg_decoder::PixelFormat::RGB24
        || pixels.len() < w * h * 3
    {
        return None;
    }
    let tw = WIDTH.min(w);
    let th = (h * tw / w).max(1);
    let image = (0..th)
        .flat_map(|y| (0..tw).map(move |x| (x * w / tw, y * h / th)))
        .map(|(x, y)| {
            let i = (y * w + x) * 3;
            Color32::from_rgb(pixels[i], pixels[i + 1], pixels[i + 2])
        })
        .collect();
    Some(ColorImage::new([tw, th], image))
}
