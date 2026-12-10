//! Decode raster pages, run homr, and write MusicXML.
use super::{
    inference::Recognizer,
    page::{analyse_page, PageMasks},
    preprocess::{self, Bgr},
    score::{page_xml, PageMapping},
};
use anyhow::{anyhow, bail, Context, Result};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbImage};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

fn decode(path: &Path) -> Result<Bgr> {
    let mut reader = ImageReader::open(path)?.with_guessed_format()?;
    let format = reader.format();
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(20_000);
    limits.max_image_height = Some(20_000);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > 19_000_000 {
        bail!("homr page exceeds the image size limit");
    }
    let orientation = decoder.orientation()?;
    let mut image = if format == Some(ImageFormat::Jpeg) {
        drop(decoder);
        let mut bytes = Vec::new();
        fs::File::open(path)?
            .take(128 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > 128 * 1024 * 1024 {
            bail!("homr JPEG exceeds the input size limit");
        }
        let decoded = libjpeg_turbo_rs::decompress_to(&bytes, libjpeg_turbo_rs::PixelFormat::Rgb)?;
        if decoded.width != width as usize || decoded.height != height as usize {
            bail!("homr JPEG dimensions changed during decoding");
        }
        DynamicImage::ImageRgb8(
            RgbImage::from_raw(width, height, decoded.data).context("invalid homr JPEG output")?,
        )
    } else {
        DynamicImage::from_decoder(decoder)?
    };
    image.apply_orientation(orientation);
    let image = image.to_rgb8();
    let (width, height) = image.dimensions();
    let mut data = image.into_raw();
    for pixel in data.as_chunks_mut::<3>().0 {
        pixel.swap(0, 2);
    }
    Ok(Bgr {
        w: width as usize,
        h: height as usize,
        data,
    })
}

fn recognize_page(recognizer: &mut Recognizer, image: &Bgr) -> Result<String> {
    let (cropped, crop) = preprocess::autocrop(image);
    let resized = preprocess::resize_image(&cropped);
    let mut gray = preprocess::clahe(&preprocess::bgr_to_gray(&resized));
    let classes = recognizer.segment(&gray)?;
    let (h, w) = (gray.h, gray.w);
    let masks = preprocess::postprocess(
        preprocess::masks(&preprocess::merge_tiles(&classes, h, w), h, w),
        &mut gray,
    );
    let page = PageMasks {
        h,
        w,
        notehead: &masks.notehead,
        symbols: &masks.symbols,
        staff: &masks.staff,
        clefs_keys: &masks.clefs_keys,
        stem_rests: &masks.stems_rest,
    };
    let staffs = analyse_page(&page).map_err(|error| anyhow!(error))?;
    let mapping = PageMapping {
        cropped: (cropped.h, cropped.w),
        preprocessed: (h, w),
        crop: (crop.0 as f64, crop.1 as f64),
    };
    page_xml(&staffs, &gray, &mapping, &mut |canvas| {
        recognizer
            .predict(canvas)
            .map_err(|error| format!("{error:#}"))
    })
    .map_err(|error| anyhow!(error))
}

/// Recognize raster pages using the installed homr models.
pub fn recognize_raster_pages(models: &Path, pages: &[PathBuf], output: &Path) -> Result<()> {
    recognize_with(models, pages, output, None)
}

/// Recognize raster pages with the filenames from a compatible model release.
pub fn recognize_raster_pages_with_model_files(
    models: &Path,
    names: [&str; 3],
    pages: &[PathBuf],
    output: &Path,
) -> Result<()> {
    recognize_with(models, pages, output, Some(names))
}

fn recognize_with(
    models: &Path,
    pages: &[PathBuf],
    output: &Path,
    names: Option<[&str; 3]>,
) -> Result<()> {
    use crate::score_progress::{report, ScorePhase};
    if pages.is_empty() || pages.len() > 256 {
        bail!("invalid homr page count");
    }
    report(ScorePhase::LoadingScoreModel, None)?;
    let mut recognizer = match names {
        Some(names) => Recognizer::load_files(models, names)?,
        None => Recognizer::load(models)?,
    };
    report(ScorePhase::RecognizingScore, Some((0, pages.len() as u32)))?;
    let mut documents = Vec::new();
    for (index, path) in pages.iter().enumerate() {
        let image = decode(path).with_context(|| format!("cannot decode page {}", index + 1))?;
        documents.push(
            recognize_page(&mut recognizer, &image)
                .with_context(|| format!("cannot recognize page {}", index + 1))?,
        );
        report(
            ScorePhase::RecognizingScore,
            Some(((index + 1) as u32, pages.len() as u32)),
        )?;
    }
    report(ScorePhase::WritingScore, None)?;
    let score = super::multipage::merge(&documents)?;
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(output)?;
    file.write_all(score.as_bytes())?;
    file.flush()?;
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/homr/input.rs"]
mod tests;
