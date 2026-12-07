//! Tiled inference for the Real-ESRGAN models.

use anyhow::{anyhow, bail, Result};
use image::{DynamicImage, ImageDecoder, ImageReader, RgbImage};
use ort::{session::Session, value::Tensor};
use std::path::Path;

const TILE: u32 = 128;
const PAD: u32 = 16;
const MAX_EDGE: u32 = 20_000;
const MAX_OUTPUT_PIXELS: u64 = 19_000_000;

/// Enhance one image using an ONNX model and save its native-scale PNG output.
pub fn run(model: &Path, input: &Path, output: &Path, scale: u32) -> Result<()> {
    if !matches!(scale, 2 | 4) {
        bail!("unsupported Real-ESRGAN scale");
    }
    let mut reader = ImageReader::open(input)?.with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_EDGE);
    limits.max_image_height = Some(MAX_EDGE);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    let (width, height) = decoder.dimensions();
    let out_width = width
        .checked_mul(scale)
        .ok_or_else(|| anyhow!("image too wide"))?;
    let out_height = height
        .checked_mul(scale)
        .ok_or_else(|| anyhow!("image too tall"))?;
    if out_width > MAX_EDGE
        || out_height > MAX_EDGE
        || u64::from(out_width) * u64::from(out_height) > MAX_OUTPUT_PIXELS
    {
        bail!("enhanced image exceeds size limit");
    }
    let orientation = decoder.orientation()?;
    let mut decoded = DynamicImage::from_decoder(decoder)?;
    decoded.apply_orientation(orientation);
    let rgba = decoded.to_rgba8();
    let (width, height) = rgba.dimensions();
    let mut rgb = RgbImage::new(width, height);
    for (source, target) in rgba.pixels().zip(rgb.pixels_mut()) {
        let alpha = u32::from(source[3]);
        for channel in 0..3 {
            target[channel] =
                ((u32::from(source[channel]) * alpha + 255 * (255 - alpha) + 127) / 255) as u8;
        }
    }
    let env = ort::init()
        .with_execution_providers([ort::ep::CPU::default().build()])
        .build()?;
    let mut session = Session::builder(&env)?
        .with_auto_device(ort::session::builder::AutoDevicePolicy::PreferCPU)
        .map_err(|error| anyhow!("{error}"))?
        .with_intra_threads(4)
        .map_err(|error| anyhow!("{error}"))?
        .commit_from_file(model)?;
    let mut result = RgbImage::new(width * scale, height * scale);
    let total = width.div_ceil(TILE) * height.div_ceil(TILE);
    let mut done = 0;
    for y in (0..height).step_by(TILE as usize) {
        for x in (0..width).step_by(TILE as usize) {
            let right = (x + TILE).min(width);
            let bottom = (y + TILE).min(height);
            let left_pad = x.saturating_sub(PAD);
            let top_pad = y.saturating_sub(PAD);
            let right_pad = (right + PAD).min(width);
            let bottom_pad = (bottom + PAD).min(height);
            let w = ((right_pad - left_pad) as usize).next_multiple_of(2);
            let h = ((bottom_pad - top_pad) as usize).next_multiple_of(2);
            let mut pixels = vec![0f32; 3 * w * h];
            for row in 0..h {
                for column in 0..w {
                    let pixel = rgb.get_pixel(
                        (left_pad + column as u32).min(right_pad - 1),
                        (top_pad + row as u32).min(bottom_pad - 1),
                    );
                    for channel in 0..3 {
                        pixels[channel * w * h + row * w + column] =
                            f32::from(pixel[channel]) / 255.0;
                    }
                }
            }
            let tensor = Tensor::from_array(([1usize, 3, h, w], pixels))?;
            let outputs = session.run(ort::inputs!["input" => tensor])?;
            let (shape, values) = outputs["output"].try_extract_tensor::<f32>()?;
            if shape.as_ref()
                != [
                    1,
                    3,
                    (h * scale as usize) as i64,
                    (w * scale as usize) as i64,
                ]
                || values.iter().any(|v| !v.is_finite())
            {
                bail!("invalid Real-ESRGAN output");
            }
            let (ow, oh) = (w * scale as usize, h * scale as usize);
            for oy in y * scale..bottom * scale {
                for ox in x * scale..right * scale {
                    let offset =
                        (oy - top_pad * scale) as usize * ow + (ox - left_pad * scale) as usize;
                    let pixel = result.get_pixel_mut(ox, oy);
                    for channel in 0..3 {
                        pixel[channel] = (values[channel * ow * oh + offset] * 255.0)
                            .round()
                            .clamp(0.0, 255.0) as u8;
                    }
                }
            }
            done += 1;
            println!("tile={done} total={total}");
        }
    }
    result.save_with_format(output, image::ImageFormat::Png)?;
    Ok(())
}
