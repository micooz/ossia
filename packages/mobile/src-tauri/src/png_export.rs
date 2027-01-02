use crate::error::Error;
use base64::prelude::*;
use imagequant::RGBA;
use png::{BitDepth, ColorType};
use std::io::Cursor;

/// Quantize the composited canvas with the same quality scale as desktop.
/// The web view sends only compressed pages and bypasses this step at 100%.
pub(crate) fn quantize(input: &str, quality: u8) -> Result<String, Error> {
    if !(30..100).contains(&quality) || input.len() > 96 * 1024 * 1024 {
        return Err(Error::Invalid);
    }
    let source = BASE64_STANDARD.decode(input).map_err(|_| Error::Invalid)?;
    let mut decoder = png::Decoder::new(Cursor::new(source));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|_| Error::Invalid)?;
    let (width, height) = reader.info().size();
    if u64::from(width) * u64::from(height) > 16_777_216 {
        return Err(Error::Invalid);
    }
    let mut data = vec![0; reader.output_buffer_size().ok_or(Error::Invalid)?];
    let frame = reader.next_frame(&mut data).map_err(|_| Error::Invalid)?;
    if frame.width != width || frame.height != height {
        return Err(Error::Invalid);
    }
    let pixels: Vec<RGBA> = data
        .chunks_exact(frame.color_type.samples())
        .map(|p| match frame.color_type {
            ColorType::Rgb => RGBA::new(p[0], p[1], p[2], 255),
            ColorType::Rgba => RGBA::new(p[0], p[1], p[2], p[3]),
            ColorType::Grayscale => RGBA::new(p[0], p[0], p[0], 255),
            ColorType::GrayscaleAlpha => RGBA::new(p[0], p[0], p[0], p[1]),
            ColorType::Indexed => unreachable!("expanded palette"),
        })
        .collect();
    drop(data);
    drop(reader);
    let mut attributes = imagequant::Attributes::new();
    attributes
        .set_quality(0, quality)
        .map_err(|_| Error::Invalid)?;
    let mut image = attributes
        .new_image(pixels, width as usize, height as usize, 0.)
        .map_err(|_| Error::Invalid)?;
    let mut result = attributes
        .quantize(&mut image)
        .map_err(|_| Error::Invalid)?;
    let (palette, indices) = result.remapped(&mut image).map_err(|_| Error::Invalid)?;
    let mut output = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut output, width, height);
        encoder.set_color(ColorType::Indexed);
        encoder.set_depth(BitDepth::Eight);
        encoder.set_palette(
            palette
                .iter()
                .flat_map(|p| [p.r, p.g, p.b])
                .collect::<Vec<_>>(),
        );
        if palette.iter().any(|p| p.a != 255) {
            encoder.set_trns(palette.iter().map(|p| p.a).collect::<Vec<_>>());
        }
        let mut writer = encoder.write_header().map_err(|_| Error::Invalid)?;
        writer
            .write_image_data(&indices)
            .map_err(|_| Error::Invalid)?;
    }
    Ok(BASE64_STANDARD.encode(output))
}

#[cfg(test)]
#[path = "../tests/png_export.rs"]
mod tests;
