use crate::{invalid, storage, Result};
use image::{imageops::FilterType, DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use serde_json::{json, Value};
use std::{
    io::{BufWriter, Cursor, Write},
    path::Path,
    sync::Mutex,
};

const MAX_PIXELS: u64 = 19_000_000;
const MAX_EDGE: u32 = 20_000;
const MAX_BYTES: u64 = 128 * 1024 * 1024;
static RESIZE_WORKER: Mutex<()> = Mutex::new(());

pub(super) fn resize(path: &str, output_path: &str, scale: f64, bytes: &[u8]) -> Result<Value> {
    if !scale.is_finite() || !(1.0..=4.0).contains(&scale) || scale == 1.0 {
        return Err(invalid("scale must be greater than 1 and at most 4"));
    }
    let output = Path::new(&output_path);
    if !output.is_absolute()
        || !output
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
    {
        return Err(invalid("outputPath must be an absolute PNG path"));
    }
    let input_format = image::guess_format(bytes).map_err(|e| invalid(e.to_string()))?;
    let format = match input_format {
        ImageFormat::Png => ossia_types::OmrSourceFormat::Png,
        ImageFormat::Jpeg => ossia_types::OmrSourceFormat::Jpeg,
        _ => return Err(invalid("resize-image supports PNG and JPEG images")),
    };
    ossia_models::formats::validate(format, None, None, bytes)?;
    let _guard = RESIZE_WORKER
        .lock()
        .map_err(|_| storage("image resize worker unavailable"))?;
    let mut reader = ImageReader::with_format(Cursor::new(bytes), input_format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_EDGE);
    limits.max_image_height = Some(MAX_EDGE);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|e| invalid(e.to_string()))?;
    let (w, h) = decoder.dimensions();
    let width = (f64::from(w) * scale).round() as u32;
    let height = (f64::from(h) * scale).round() as u32;
    if width > MAX_EDGE || height > MAX_EDGE || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(invalid(
            "resized image exceeds the 19 megapixel or 20,000 pixel edge limit",
        ));
    }
    let orientation = decoder.orientation().map_err(|e| invalid(e.to_string()))?;
    let mut decoded = DynamicImage::from_decoder(decoder).map_err(|e| invalid(e.to_string()))?;
    decoded.apply_orientation(orientation);
    let (w, h) = (decoded.width(), decoded.height());
    let (width, height) = (
        (f64::from(w) * scale).round() as u32,
        (f64::from(h) * scale).round() as u32,
    );
    let rgba = decoded.to_rgba8();
    let mut rgb = image::RgbImage::new(w, h);
    for (src, dst) in rgba.pixels().zip(rgb.pixels_mut()) {
        let a = u32::from(src[3]);
        for c in 0..3 {
            dst[c] = ((u32::from(src[c]) * a + 255 * (255 - a) + 127) / 255) as u8;
        }
    }
    let horizontal = image::imageops::resize(&rgb, width, h, FilterType::Lanczos3);
    let resized = image::imageops::resize(&horizontal, width, height, FilterType::Lanczos3);
    let parent = output
        .parent()
        .ok_or_else(|| invalid("outputPath has no parent"))?;
    let mut file = tempfile::NamedTempFile::new_in(parent).map_err(storage)?;
    {
        let mut writer = BufWriter::new(file.as_file_mut());
        DynamicImage::ImageRgb8(resized)
            .write_to(&mut writer, ImageFormat::Png)
            .map_err(storage)?;
        writer.flush().map_err(storage)?;
    }
    if file.as_file().metadata().map_err(storage)?.len() > MAX_BYTES {
        return Err(invalid("resized PNG exceeds 128 MiB"));
    }
    file.persist_noclobber(output)
        .map_err(|e| storage(e.error))?;
    Ok(
        json!({"action":"resize-image", "inputPath":path, "outputPath":output_path, "inputWidth":w, "inputHeight":h, "width":width, "height":height, "scale":scale}),
    )
}

#[cfg(test)]
#[path = "../../tests/utils/image_resize.rs"]
mod tests;
