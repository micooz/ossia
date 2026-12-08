//! Decode raster pages and run the provisional local OMR pipeline.
use super::{write_musicxml_draft, PageRecognizer, ScoreAssembly};
use anyhow::{bail, Context, Result};
use image::{DynamicImage, ImageDecoder, ImageReader};
use std::{
    io::Write,
    path::{Path, PathBuf},
};

const MAX_EDGE: u32 = 20_000;
const MAX_PIXELS: u64 = 19_000_000;
const MAX_PAGES: usize = 256;

fn gray(pixel: [u8; 4]) -> u8 {
    let alpha = u32::from(pixel[3]);
    let channel = |v: u8| (u32::from(v) * alpha + 255 * (255 - alpha) + 127) / 255;
    ((channel(pixel[0]) * 19595 + channel(pixel[1]) * 38470 + channel(pixel[2]) * 7471 + 0x8000)
        >> 16) as u8
}

fn read_page(path: &Path) -> Result<(Vec<u8>, usize, usize)> {
    let mut reader = ImageReader::open(path)?.with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_EDGE);
    limits.max_image_height = Some(MAX_EDGE);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        bail!("Copisteria page exceeds the image size limit");
    }
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    let image = image.to_rgba8();
    let (width, height) = image.dimensions();
    let pixels = image.pixels().map(|pixel| gray(pixel.0)).collect();
    Ok((pixels, width as usize, height as usize))
}

/// Run a provisional multi-page raster recognition job into a new MusicXML file.
/// Pages must already be rasterized; PDF/TIFF page extraction and job supervision
/// belong to the caller. The writer is experimental and may omit notation.
pub fn recognize_raster_pages(models: &Path, pages: &[PathBuf], output: &Path) -> Result<()> {
    if pages.is_empty() || pages.len() > MAX_PAGES {
        bail!("invalid Copisteria page count");
    }
    use crate::score_progress::{report, ScorePhase};
    report(ScorePhase::LoadingScoreModel, None)?;
    let mut recognizer = profile!("load-models", PageRecognizer::load(models))?;
    let mut score = ScoreAssembly::default();
    report(ScorePhase::RecognizingScore, Some((0, pages.len() as u32)))?;
    for (index, path) in pages.iter().enumerate() {
        let (gray, width, height) = profile!("decode-page", read_page(path))
            .with_context(|| format!("cannot decode page {}", index + 1))?;
        let mut page = profile!(
            "recognize-page",
            recognizer.recognize_page(&gray, width, height)
        )
        .with_context(|| format!("cannot recognize page {}", index + 1))?;
        let mask = super::ink_mask(&gray, width, height)?;
        super::rest_guard::reject_suspected_multirest(&page, &mask)?;
        super::ending_lines::attach_ending_spans(&mut page, &mask, index + 1 == pages.len());
        score
            .append_page(
                &page.symbols,
                &page.staves,
                &page.systems,
                &page.readings,
                recognizer.metadata(),
            )
            .with_context(|| format!("cannot assemble page {}", index + 1))?;
        report(
            ScorePhase::RecognizingScore,
            Some(((index + 1) as u32, pages.len() as u32)),
        )?;
    }
    report(ScorePhase::WritingScore, None)?;
    let xml = profile!("write-musicxml", write_musicxml_draft(&score))?;
    let parent = output
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(xml.as_bytes())?;
    file.flush()?;
    file.persist_noclobber(output)
        .map_err(|error| error.error)?;
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/copisteria/input.rs"]
mod tests;
