//! Context model over the detected symbols of adjacent systems.
use super::Array;
use anyhow::{anyhow, bail, Result};
use ort::{
    session::{Session, SessionInputValue},
    value::Tensor,
};
use std::{collections::BTreeMap, path::Path};

/// Batched token features. All vectors describe a single sequence in page order.
#[derive(Clone)]
pub struct EvidenceInput {
    pub family: Vec<i16>,
    pub class_ids: Vec<i16>,
    pub class_probabilities: Vec<f32>,
    pub probability: Vec<f32>,
    pub geometry: Vec<f32>,
    pub staff_position: Vec<i8>,
    pub staff_count: Vec<i8>,
    pub system: Vec<i16>,
    pub column: Vec<i32>,
    pub position_value: Vec<i8>,
    pub position_probability: Vec<f32>,
    pub dots: Vec<f32>,
    pub voice: Vec<f32>,
    pub grace: Vec<f32>,
    pub stem: Vec<f32>,
    pub class_mask: Vec<i8>,
    pub attribute_mask: Vec<i8>,
    pub padding: Vec<bool>,
}

/// CPU-backed Copisteria context model.
pub struct Evidence {
    session: Session,
}

impl Evidence {
    /// Load the published evidence graph.
    pub fn load(directory: &Path) -> Result<Self> {
        let env = super::environment()?;
        let session = Session::builder(env)?
            .with_auto_device(ort::session::builder::AutoDevicePolicy::PreferCPU)
            .map_err(|error| anyhow!("{error}"))?
            .with_intra_threads(super::inference_threads())
            .map_err(|error| anyhow!("{error}"))?
            .commit_from_file(directory.join("copista-evidence.onnx"))?;
        Ok(Self { session })
    }

    /// Run contextual inference for between one and 1024 detected symbols.
    pub fn infer(&mut self, input: EvidenceInput) -> Result<BTreeMap<String, Array>> {
        let n = input.family.len();
        if n == 0 || n > 1024 {
            bail!("invalid Copisteria token count");
        }
        macro_rules! tensor {
            ($name:literal, $field:ident, $size:expr) => {{
                if input.$field.len() != n * $size {
                    bail!("invalid Copisteria input {}", $name);
                }
                let shape = if $size == 1 {
                    vec![1, n]
                } else {
                    vec![1, n, $size]
                };
                (
                    $name,
                    SessionInputValue::from(Tensor::from_array((shape, input.$field))?),
                )
            }};
        }
        let values = vec![
            tensor!("fam", family, 1),
            tensor!("cls_ids", class_ids, 3),
            tensor!("cls_p", class_probabilities, 3),
            tensor!("p", probability, 1),
            tensor!("geo", geometry, 13),
            tensor!("staffpos", staff_position, 1),
            tensor!("nstaves", staff_count, 1),
            tensor!("sys", system, 1),
            tensor!("col", column, 1),
            tensor!("pos_v", position_value, 1),
            tensor!("pos_p", position_probability, 1),
            tensor!("dots_p", dots, 4),
            tensor!("voice_p", voice, 4),
            tensor!("grace_p", grace, 3),
            tensor!("stem_p", stem, 3),
            tensor!("cls_mask", class_mask, 1),
            tensor!("attr_mask", attribute_mask, 1),
            tensor!("pad", padding, 1),
        ];
        let outputs = self.session.run(values)?;
        let mut result = BTreeMap::new();
        for (name, value) in outputs.iter() {
            let (shape, data) = value.try_extract_tensor::<f32>()?;
            if data.iter().any(|v| !v.is_finite()) {
                bail!("non-finite Copisteria output {name}");
            }
            result.insert(
                name.to_string(),
                Array {
                    shape: shape.iter().map(|v| *v as usize).collect(),
                    values: data.to_vec(),
                },
            );
        }
        Ok(result)
    }
}
