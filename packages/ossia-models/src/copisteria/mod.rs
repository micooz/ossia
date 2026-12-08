//! Copista's detector graphs. Layout interpretation and score writing are separate.

use anyhow::{anyhow, bail, Result};
use ort::{
    session::Session,
    value::{Tensor, TensorRef},
};
use std::{path::Path, sync::OnceLock};

macro_rules! profile {
    ($name:expr, $expression:expr) => {{
        #[cfg(feature = "copisteria-profile")]
        let started = std::time::Instant::now();
        let result = $expression;
        #[cfg(feature = "copisteria-profile")]
        eprintln!(
            "copisteria-profile\t{}\t{:.3}",
            $name,
            started.elapsed().as_secs_f64() * 1000.0
        );
        result
    }};
}

mod annotations;
pub use annotations::{measure_annotations, Direction, MeasureAnnotations};
mod arpeggios;
mod beams;
mod ending_lines;
mod evidence;
pub use evidence::{Evidence, EvidenceInput};
mod events;
pub use events::{bar_events, BarState, EventKind, NotatedEvent, RhythmEvidence};
mod features;
pub use features::{page_features, TokenBatch};
mod box_staves;
pub use box_staves::{assign_staff, box_staves, BoxStaff};
mod box_gaps;
pub use box_gaps::{fill_box_gaps, snap_box_bars};
mod clean;
pub use clean::clean_page;
mod image;
pub use image::{prepare_gray, PreparedPage};
mod input;
pub use input::recognize_raster_pages;
mod ink;
pub use ink::{ink_mask, ink_run, unframe_page, InkMask};
mod ink_staves;
pub use ink_staves::{ink_staves, ink_staves_from};
mod ink_segment;
pub use ink_segment::{segment_ink_system, segment_ink_system_with_cuts};
mod layout;
pub use layout::{merge_detections, ModelMetadata, Symbol};
mod measure_state;
pub use measure_state::MeasureState;
mod meter;
mod musicxml;
pub use musicxml::write_musicxml_draft;
mod parts;
pub use parts::{plan_parts, PartLayout, PartPlan};
mod page;
pub use page::{PageRecognizer, RecognizedPage};
mod links;
pub use links::{correct_system_links, decode_system_links, system_link_probabilities};
mod reading;
mod rest_guard;
pub use reading::read_context;
mod revise;
pub use revise::missed_bar_lines;
mod score;
pub use score::{ScoreAssembly, ScoreMeasure, ScorePart, ScoreStaff};
mod rhythm;
pub use rhythm::{decode_rhythm, RhythmEvent};
mod interpretation;
pub use interpretation::{interpret_context, Head, Reading};
mod symbols;
pub use symbols::{Detection, SymbolDetector};
mod systems;
pub use systems::{build_box_systems, build_ink_systems, BoxSystem};
mod slurs;
mod spanners;
mod ties;
mod voices;
mod xml_direction;
pub use voices::{assemble_voices, VoiceItem, Voices};
mod staves;
pub use staves::{find_staves, Staff, StaffLine, StaffLines};

fn environment() -> Result<&'static ort::environment::Environment> {
    static ENV: OnceLock<std::result::Result<ort::environment::Environment, String>> =
        OnceLock::new();
    ENV.get_or_init(|| {
        ort::init()
            .with_execution_providers([ort::ep::CPU::default().build()])
            .build()
            .map_err(|e| e.to_string())
    })
    .as_ref()
    .map_err(|e| anyhow!("cannot initialize Copisteria runtime: {e}"))
}

fn inference_threads() -> usize {
    #[cfg(feature = "copisteria-profile")]
    if let Some(value) = std::env::var("COPISTERIA_PROFILE_THREADS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|v| (1..=64).contains(v))
    {
        return value;
    }
    4
}

/// A contiguous FP32 tensor returned by a detector graph.
#[derive(Debug)]
pub struct Array {
    pub shape: Vec<usize>,
    pub values: Vec<f32>,
}

/// Feature map, objectness logits and bounding-box regressions for one page.
pub struct PageFeatures {
    pub features: Array,
    pub objectness: Array,
    pub regression: Array,
}

/// Classification, bounding-box refinement, attributes and base regression.
pub struct CandidatePredictions {
    pub classes: Array,
    pub refinement: Array,
    pub attributes: Array,
    pub regression: Array,
}

/// Select 3×3 local objectness maxima, ordered by descending probability.
pub fn objectness_peaks(
    objectness: &Array,
    limit: usize,
    threshold: f32,
) -> Result<Vec<(usize, usize)>> {
    let shape = &objectness.shape;
    if shape.len() != 4
        || shape[0] != 1
        || shape[1] != 1
        || shape[2] == 0
        || shape[3] == 0
        || shape[2] > 1024
        || shape[3] > 1024
        || shape[2].checked_mul(shape[3]) != Some(objectness.values.len())
        || objectness.values.iter().any(|v| !v.is_finite())
        || !threshold.is_finite()
        || !(0.0..=1.0).contains(&threshold)
    {
        bail!("invalid Copista objectness map");
    }
    let (height, width) = (shape[2], shape[3]);
    let probabilities: Vec<f32> = objectness
        .values
        .iter()
        .map(|v| 1.0 / (1.0 + (-v).exp()))
        .collect();
    let mut peaks = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            let value = probabilities[index];
            if value <= threshold {
                continue;
            }
            let mut maximum = true;
            for yy in y.saturating_sub(1)..=(y + 1).min(height - 1) {
                for xx in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                    if probabilities[yy * width + xx] > value {
                        maximum = false;
                        break;
                    }
                }
                if !maximum {
                    break;
                }
            }
            if maximum {
                peaks.push((index, value));
            }
        }
    }
    peaks.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    peaks.truncate(limit);
    Ok(peaks
        .into_iter()
        .map(|(index, _)| (index / width, index % width))
        .collect())
}

/// Copista-28M detector split into a convolutional trunk and candidate verifier.
pub struct Detector {
    trunk: Session,
    verifier: Session,
}

impl Detector {
    /// Load the two graphs on the CPU. Model installation is the caller's responsibility.
    pub fn load(directory: &Path) -> Result<Self> {
        let env = environment()?;
        let load = |name: &str| -> Result<Session> {
            Ok(Session::builder(env)?
                .with_auto_device(ort::session::builder::AutoDevicePolicy::PreferCPU)
                .map_err(|error| anyhow!("{error}"))?
                .with_intra_threads(inference_threads())
                .map_err(|error| anyhow!("{error}"))?
                .commit_from_file(directory.join(name))?)
        };
        Ok(Self {
            trunk: load("copista-28m-trunk.onnx")?,
            verifier: load("copista-28m-verifier.onnx")?,
        })
    }

    /// Infer from a grayscale page normalized to 0..=1, with white represented by 1.
    pub fn features(
        &mut self,
        pixels: &[f32],
        width: usize,
        height: usize,
    ) -> Result<PageFeatures> {
        if width == 0
            || height == 0
            || width > 4096
            || height > 4096
            || !width.is_multiple_of(32)
            || !height.is_multiple_of(32)
            || width.checked_mul(height) != Some(pixels.len())
            || pixels
                .iter()
                .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
        {
            bail!("invalid Copista grayscale page");
        }
        let image = TensorRef::from_array_view(([1, 1, height, width], pixels))?;
        let output = profile!("trunk", self.trunk.run(ort::inputs!["image" => image]))?;
        let read = |name| -> Result<Array> {
            let (shape, data) = output
                .get(name)
                .ok_or_else(|| anyhow!("missing {name}"))?
                .try_extract_tensor::<f32>()?;
            if data.iter().any(|v| !v.is_finite()) {
                bail!("non-finite {name}");
            }
            Ok(Array {
                shape: shape.iter().map(|d| *d as usize).collect(),
                values: data.to_vec(),
            })
        };
        let result = profile!(
            "trunk-output-copy",
            PageFeatures {
                features: read("f")?,
                objectness: read("obj")?,
                regression: read("reg")?,
            }
        );
        let h = height / 4;
        let w = width / 4;
        if result.features.shape != [1, 192, h, w]
            || result.objectness.shape != [1, 1, h, w]
            || result.regression.shape != [1, 4, h, w]
        {
            bail!("invalid Copista trunk output dimensions");
        }
        Ok(result)
    }

    /// Classify candidate feature-map cells selected by the caller.
    pub fn verify(
        &mut self,
        page: &PageFeatures,
        y: &[i64],
        x: &[i64],
    ) -> Result<CandidatePredictions> {
        let shape = &page.features.shape;
        if shape.len() != 4
            || shape[0] != 1
            || shape[1] != 192
            || shape[2] == 0
            || shape[3] == 0
            || shape[2] > 1024
            || shape[3] > 1024
            || page.regression.shape != [1, 4, shape[2], shape[3]]
            || page.features.values.len() != 192 * shape[2] * shape[3]
            || page.regression.values.len() != 4 * shape[2] * shape[3]
            || x.len() != y.len()
            || x.is_empty()
            || x.len() > 4096
            || x.iter().any(|v| *v < 0 || *v >= shape[3] as i64)
            || y.iter().any(|v| *v < 0 || *v >= shape[2] as i64)
        {
            bail!("invalid Copista candidate coordinates or features");
        }
        let f = profile!(
            "verifier-input",
            TensorRef::from_array_view((shape.clone(), page.features.values.as_slice()))
        )?;
        let reg = TensorRef::from_array_view((
            page.regression.shape.clone(),
            page.regression.values.as_slice(),
        ))?;
        let cy = Tensor::from_array(([1, y.len()], y.to_vec()))?;
        let cx = Tensor::from_array(([1, x.len()], x.to_vec()))?;
        let output = profile!(
            "verifier",
            self.verifier
                .run(ort::inputs!["f" => f, "reg" => reg, "cy" => cy, "cx" => cx])
        )?;
        let read = |name: &str, dimensions: usize| -> Result<Array> {
            let (shape, data) = output
                .get(name)
                .ok_or_else(|| anyhow!("missing {name}"))?
                .try_extract_tensor::<f32>()?;
            if shape.as_ref() != [1, x.len() as i64, dimensions as i64]
                || data.iter().any(|v| !v.is_finite())
            {
                bail!("invalid Copista {name} output");
            }
            Ok(Array {
                shape: vec![1, x.len(), dimensions],
                values: data.to_vec(),
            })
        };
        Ok(CandidatePredictions {
            classes: read("cls", 271)?,
            refinement: read("refine", 4)?,
            attributes: read("attr", 71)?,
            regression: read("r", 4)?,
        })
    }
}
