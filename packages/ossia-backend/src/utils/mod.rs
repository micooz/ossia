use crate::Result;
use serde::Deserialize;
use serde_json::Value;

pub(crate) mod audio_separate;
pub(crate) mod image_enhance;
mod image_resize;
mod pdf_page;

pub use pdf_page::{
    rasterize_pdf_for_recognition, rasterize_pdf_for_recognition_at_dpi, run_pdf_worker,
};

/// Run a local utility selected by action.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(tag = "action", rename_all = "kebab-case", deny_unknown_fields)]
#[allow(clippy::enum_variant_names)]
pub enum UtilsArgs {
    /// Enhance an image with a native 2x or 4x Real-ESRGAN model as an asynchronous job.
    EnhanceImage {
        /// Absolute path to a PNG or JPEG image.
        path: String,
        /// Absolute path to a new PNG output.
        #[serde(rename = "outputPath")]
        output_path: String,
        /// Enabled model variant.
        model: ossia_types::RealEsrganVariant,
    },
    /// Separate a WAV audio file into stem WAV files using a local source separation model as an asynchronous job.
    SeparateAudio {
        /// Absolute path to a WAV audio file.
        path: String,
        /// Absolute path to a directory for stem WAV outputs; existing files are never overwritten.
        #[serde(rename = "outputDir")]
        output_dir: String,
        /// Enabled separation model.
        model: ossia_types::AudioSeparationModel,
        /// Stems to output; defaults to ["vocals", "accompaniment"].
        #[serde(default)]
        stems: Option<Vec<ossia_types::AudioStem>>,
    },
    /// Enlarge a PNG or JPEG into a new PNG file.
    ResizeImage {
        /// Absolute path to a PNG or JPEG image.
        path: String,
        /// Absolute path to a new PNG file; existing files are never overwritten.
        #[serde(rename = "outputPath")]
        output_path: String,
        /// Scale applied to both dimensions, greater than 1 and at most 4.
        scale: f64,
    },
    /// Render one PDF page into a new PNG file.
    PdfToImage {
        /// Absolute path to a PDF file.
        path: String,
        /// Absolute path to a new PNG file; existing files are never overwritten.
        #[serde(rename = "outputPath")]
        output_path: String,
        /// Page number, starting at 1.
        page: u32,
        /// Rendering resolution in DPI, from 72 to 600.
        dpi: u32,
    },
}

pub(crate) fn run(args: UtilsArgs) -> Result<Value> {
    match args {
        UtilsArgs::EnhanceImage { .. } => Err(crate::invalid("enhance-image requires a job")),
        UtilsArgs::SeparateAudio { .. } => Err(crate::invalid("separate-audio requires a job")),
        UtilsArgs::ResizeImage {
            path,
            output_path,
            scale,
        } => {
            let bytes = crate::read_input_file(&path, "resize image")?;
            image_resize::resize(&path, &output_path, scale, &bytes)
        }
        UtilsArgs::PdfToImage {
            path,
            output_path,
            page,
            dpi,
        } => {
            let bytes = crate::read_input_file(&path, "render PDF page")?;
            pdf_page::render(&path, &output_path, page, dpi, &bytes)
        }
    }
}
