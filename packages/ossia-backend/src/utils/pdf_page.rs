use crate::{invalid, storage, Result};
use hayro::{
    hayro_interpret::InterpreterSettings, hayro_syntax::Pdf, vello_cpu::color::palette::css::WHITE,
    PixmapSettings, RenderCache, RenderSettings,
};
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};

const MAX_PIXELS: u64 = 19_000_000;
const MAX_EDGE: f64 = 20_000.0;
const MAX_INPUT: u64 = 128 * 1024 * 1024;
const WORKER_TIMEOUT: Duration = Duration::from_secs(90);
static PDF_WORKER: Mutex<()> = Mutex::new(());

pub(super) fn render(
    path: &str,
    output_path: &str,
    page: u32,
    dpi: u32,
    bytes: &[u8],
) -> Result<Value> {
    let output = Path::new(output_path);
    if !output.is_absolute()
        || !output
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
    {
        return Err(invalid("outputPath must be an absolute PNG path"));
    }
    validate_parameters(page, dpi).map_err(invalid)?;
    if output.exists() {
        return Err(invalid("outputPath already exists"));
    }
    let _guard = PDF_WORKER
        .lock()
        .map_err(|_| storage("PDF worker unavailable"))?;
    let temp = tempfile::tempdir().map_err(storage)?;
    fs::write(temp.path().join("input.pdf"), bytes).map_err(storage)?;
    let log_path = temp.path().join("worker.log");
    let log = fs::File::create(&log_path).map_err(storage)?;
    let mut child = Command::new(std::env::current_exe().map_err(storage)?)
        .arg("__pdf_worker")
        .arg(page.to_string())
        .arg(dpi.to_string())
        .current_dir(temp.path())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::from(log))
        .spawn()
        .map_err(storage)?;
    let start = Instant::now();
    let status = loop {
        if fs::metadata(&log_path).is_ok_and(|metadata| metadata.len() > 1024 * 1024) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(invalid("PDF worker log exceeds its limit"));
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < WORKER_TIMEOUT => {
                std::thread::sleep(Duration::from_millis(50))
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(invalid("PDF rendering timed out"));
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(storage(error));
            }
        }
    };
    if !status.success() {
        let log = fs::read_to_string(log_path).unwrap_or_default();
        return Err(invalid(format!(
            "PDF rendering failed: {}",
            log.chars().take(2000).collect::<String>().trim()
        )));
    }
    let result: Value =
        serde_json::from_slice(&fs::read(temp.path().join("result.json")).map_err(storage)?)
            .map_err(storage)?;
    let png_path = temp.path().join("output.png");
    if fs::metadata(&png_path).map_err(storage)?.len() > MAX_INPUT {
        return Err(invalid("rendered PNG exceeds 128 MiB"));
    }
    let parent = output
        .parent()
        .ok_or_else(|| invalid("outputPath has no parent"))?;
    let mut file = tempfile::NamedTempFile::new_in(parent).map_err(storage)?;
    std::io::copy(&mut fs::File::open(png_path).map_err(storage)?, &mut file).map_err(storage)?;
    file.flush().map_err(storage)?;
    file.persist_noclobber(output)
        .map_err(|e| storage(e.error))?;
    Ok(
        json!({"action":"pdf-to-image", "inputPath":path, "outputPath":output_path, "page":page, "pageCount":result["pageCount"], "dpi":dpi, "width":result["width"], "height":result["height"]}),
    )
}

fn validate_parameters(page: u32, dpi: u32) -> std::result::Result<(), String> {
    if page == 0 {
        return Err("page must be at least 1".into());
    }
    if !(72..=600).contains(&dpi) {
        return Err("dpi must be between 72 and 600".into());
    }
    Ok(())
}

/// Render a single PDF page in a supervised process using its private working directory.
pub fn run_pdf_worker() -> std::result::Result<(), String> {
    let args: Vec<_> = std::env::args().skip(2).collect();
    if args.len() != 2 {
        return Err("invalid PDF worker arguments".into());
    }
    let page: u32 = args[0].parse().map_err(|_| "invalid page")?;
    let dpi: u32 = args[1].parse().map_err(|_| "invalid dpi")?;
    validate_parameters(page, dpi)?;
    let metadata = fs::symlink_metadata("input.pdf").map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_INPUT {
        return Err("invalid PDF input size".into());
    }
    let bytes = fs::read("input.pdf").map_err(|e| e.to_string())?;
    let (png, result) = render_bytes(bytes, page, dpi)?;
    fs::write("output.png", png).map_err(|e| e.to_string())?;
    fs::write(
        "result.json",
        serde_json::to_vec(&result).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn render_bytes(
    bytes: Vec<u8>,
    page: u32,
    dpi: u32,
) -> std::result::Result<(Vec<u8>, Value), String> {
    validate_parameters(page, dpi)?;
    let pdf = Pdf::new(bytes).map_err(|e| format!("invalid or unsupported PDF: {e:?}"))?;
    render_document_page(&pdf, page, dpi, false)
}

fn render_document_page(
    pdf: &Pdf,
    page: u32,
    dpi: u32,
    align_pixels: bool,
) -> std::result::Result<(Vec<u8>, Value), String> {
    validate_parameters(page, dpi)?;
    let pages = pdf.pages();
    let p = pages
        .get((page - 1) as usize)
        .ok_or_else(|| format!("page {page} is out of range ({} pages)", pages.len()))?;
    let (w, h) = p.render_dimensions();
    let scale = dpi as f32 / 72.0;
    let width = (f64::from(w) * f64::from(dpi) / 72.0).ceil();
    let height = (f64::from(h) * f64::from(dpi) / 72.0).ceil();
    if !width.is_finite()
        || !height.is_finite()
        || width < 1.0
        || height < 1.0
        || width > MAX_EDGE
        || height > MAX_EDGE
        || width * height > MAX_PIXELS as f64
    {
        return Err("PDF page exceeds the 19 megapixel or 20,000 pixel edge limit".into());
    }
    let fitted_scale = |dimension: f32, pixels: f64| {
        let mut value = pixels as f32 / dimension;
        if (dimension * value) < pixels as f32 {
            value = value.next_up();
        }
        value
    };
    let pix = hayro::render(
        p,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &RenderSettings {
            force_image_interpolation: align_pixels,
            ..RenderSettings::default()
        },
        &PixmapSettings {
            x_scale: if align_pixels {
                fitted_scale(w, width)
            } else {
                scale
            },
            y_scale: if align_pixels {
                fitted_scale(h, height)
            } else {
                scale
            },
            bg_color: WHITE,
        },
    );
    let png = pix.into_png().map_err(|e| e.to_string())?;
    let (width, height) = image::ImageReader::new(std::io::Cursor::new(&png))
        .with_guessed_format()
        .map_err(|e| e.to_string())?
        .into_dimensions()
        .map_err(|e| e.to_string())?;
    Ok((
        png,
        json!({"pageCount": pages.len(), "width": width, "height": height}),
    ))
}

/// Rasterize all pages for a supervised local recognition worker.
/// The output directory must be a private, initially empty job directory.
pub fn rasterize_pdf_for_recognition(
    input: &Path,
    directory: &Path,
    max_pages: usize,
) -> std::result::Result<Vec<PathBuf>, String> {
    rasterize_recognition_pages(input, directory, max_pages, 200, false)
}

/// Rasterize recognition pages at the requested resolution.
pub fn rasterize_pdf_for_recognition_at_dpi(
    input: &Path,
    directory: &Path,
    max_pages: usize,
    dpi: u32,
) -> std::result::Result<Vec<PathBuf>, String> {
    rasterize_recognition_pages(input, directory, max_pages, dpi, true)
}

fn rasterize_recognition_pages(
    input: &Path,
    directory: &Path,
    max_pages: usize,
    dpi: u32,
    align_pixels: bool,
) -> std::result::Result<Vec<PathBuf>, String> {
    validate_parameters(1, dpi)?;
    let metadata = fs::symlink_metadata(input).map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_INPUT {
        return Err("invalid PDF input size".into());
    }
    let pdf = Pdf::new(fs::read(input).map_err(|e| e.to_string())?)
        .map_err(|e| format!("invalid or unsupported PDF: {e:?}"))?;
    let count = pdf.pages().len();
    if count == 0 || count > max_pages.min(256) {
        return Err("invalid PDF page count".into());
    }
    let mut paths = Vec::with_capacity(count);
    for page in 1..=count {
        let (png, _) = render_document_page(&pdf, page as u32, dpi, align_pixels)?;
        let path = directory.join(format!("page-{page:04}.png"));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| e.to_string())?;
        file.write_all(&png).map_err(|e| e.to_string())?;
        paths.push(path);
    }
    Ok(paths)
}

#[cfg(test)]
#[path = "../../tests/utils/pdf_page.rs"]
mod tests;
