//! CPU ONNX inference for homr's segmentation and transformer models.
use super::{
    preprocess, staff_image,
    tokens::{Symbol, Vocab},
    warp::Gray,
};
use anyhow::{anyhow, bail, Context, Result};
use ort::{
    session::{Session, SessionInputValue},
    value::{DynValue, Tensor},
};
use std::{collections::HashMap, path::Path, sync::OnceLock};

const SEGMENTATION: &str = "segnet_308-3296ccd40960f90ca6ab9c035cca945675d30a0f.onnx";
const ENCODER: &str = "encoder_pytorch_model_509-2293bba14bfea47d9d28411339362af15fce4c31.onnx";
const DECODER: &str = "decoder_pytorch_model_509-2293bba14bfea47d9d28411339362af15fce4c31.onnx";
const PIXELS: usize = 320 * 320;
const CACHE_COUNT: usize = 32;
const MAX_TOKENS: usize = 608;

pub(super) struct Recognizer {
    segmentation: Session,
    encoder: Session,
    decoder: Session,
    vocabulary: Vocab,
}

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
    .map_err(|error| anyhow!("cannot initialize homr ONNX runtime: {error}"))
}

fn tensor<
    T: ort::value::PrimitiveTensorElementType + std::fmt::Debug + Clone + Send + Sync + 'static,
>(
    shape: Vec<usize>,
    values: Vec<T>,
) -> Result<DynValue> {
    Ok(Tensor::from_array((shape, values))?.into_dyn())
}

fn run(
    session: &mut Session,
    values: &HashMap<String, DynValue>,
) -> Result<HashMap<String, DynValue>> {
    let names: Vec<String> = session
        .inputs()
        .iter()
        .map(|input| input.name().to_owned())
        .collect();
    let inputs: Vec<(&str, SessionInputValue<'_>)> = names
        .iter()
        .map(|name| {
            values
                .get(name)
                .map(|value| (name.as_str(), value.into()))
                .with_context(|| format!("missing homr input {name}"))
        })
        .collect::<Result<_>>()?;
    Ok(session
        .run(inputs)?
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect())
}

fn argmax(values: &[f32]) -> Result<usize> {
    if values.is_empty() || values.iter().any(|value| !value.is_finite()) {
        bail!("invalid homr model logits");
    }
    Ok(values
        .iter()
        .enumerate()
        .fold((0, f32::NEG_INFINITY), |best, (index, &value)| {
            if value > best.1 {
                (index, value)
            } else {
                best
            }
        })
        .0)
}

impl Recognizer {
    pub(super) fn load(directory: &Path) -> Result<Self> {
        Self::load_files(directory, [SEGMENTATION, ENCODER, DECODER])
    }

    pub(super) fn load_files(directory: &Path, names: [&str; 3]) -> Result<Self> {
        let env = environment()?;
        let load = |name: &str| -> Result<Session> {
            Ok(Session::builder(env)?
                .with_auto_device(ort::session::builder::AutoDevicePolicy::PreferCPU)
                .map_err(|e| anyhow!("{e}"))?
                .with_intra_threads(4)
                .map_err(|e| anyhow!("{e}"))?
                .commit_from_file(directory.join(name))?)
        };
        Ok(Self {
            segmentation: load(names[0])?,
            encoder: load(names[1])?,
            decoder: load(names[2])?,
            vocabulary: Vocab::default(),
        })
    }

    pub(super) fn segment(&mut self, gray: &Gray) -> Result<Vec<Vec<u8>>> {
        let origins = preprocess::tile_origins(gray.h, gray.w);
        let mut classes = Vec::with_capacity(origins.len());
        for batch in origins.chunks(8) {
            let data = batch
                .iter()
                .flat_map(|&(y, x)| preprocess::tile_input(gray, y, x))
                .collect::<Vec<_>>();
            let input = Tensor::from_array(([batch.len(), 3, 320, 320], data))?;
            let outputs = self.segmentation.run(ort::inputs!["input" => input])?;
            let (shape, values) = outputs["output"].try_extract_tensor::<f32>()?;
            if shape.as_ref() != [batch.len() as i64, 6, 320, 320] {
                bail!("invalid homr segmentation output shape");
            }
            for index in 0..batch.len() {
                let mut result = vec![0u8; PIXELS];
                let offset = index * 6 * PIXELS;
                for pixel in 0..PIXELS {
                    let mut best = f32::NEG_INFINITY;
                    for class in 0..6 {
                        let value = values[offset + class * PIXELS + pixel];
                        if !value.is_finite() {
                            bail!("invalid homr segmentation output");
                        }
                        if value > best {
                            best = value;
                            result[pixel] = class as u8;
                        }
                    }
                }
                classes.push(result);
            }
        }
        Ok(classes)
    }

    pub(super) fn predict(&mut self, canvas: &Gray) -> Result<Vec<Symbol>> {
        let image = staff_image::to_model_input(canvas);
        let input = Tensor::from_array(([1usize, 1, 256, 1280], image))?;
        let outputs = self.encoder.run(ort::inputs!["input" => input])?;
        let (shape, data) = outputs["output"].try_extract_tensor::<f32>()?;
        if shape.as_ref() != [1, 1280, 512] || data.iter().any(|value| !value.is_finite()) {
            bail!("invalid homr encoder output");
        }
        let context = data.to_vec();
        drop(outputs);
        let mut cache = (0..CACHE_COUNT)
            .map(|_| tensor(vec![1, 8, 0, 64], Vec::<f32>::new()))
            .collect::<Result<Vec<_>>>()?;
        let mut previous = [1i64, 0, 0, 0, 0];
        let mut symbols = Vec::new();
        for step in 0..MAX_TOKENS {
            let mut input = HashMap::new();
            for (name, token) in ["rhythms", "pitchs", "lifts", "articulations", "slurs"]
                .into_iter()
                .zip(previous)
            {
                input.insert(name.to_owned(), tensor(vec![1, 1], vec![token])?);
            }
            let length = if step == 0 { 1280 } else { 1 };
            input.insert(
                "context".into(),
                tensor(vec![1, length, 512], context[..length * 512].to_vec())?,
            );
            input.insert("cache_len".into(), tensor(vec![1], vec![step as i64])?);
            for (index, value) in cache.into_iter().enumerate() {
                input.insert(format!("cache_in{index}"), value);
            }
            let mut outputs = run(&mut self.decoder, &input)?;
            let mut tokens = [0usize; 6];
            for (index, name) in [
                "out_rhythms",
                "out_pitchs",
                "out_lifts",
                "out_positions",
                "out_articulations",
                "out_slurs",
            ]
            .into_iter()
            .enumerate()
            {
                let (_, values) = outputs
                    .get(name)
                    .with_context(|| format!("missing homr output {name}"))?
                    .try_extract_tensor::<f32>()?;
                tokens[index] = argmax(values)?;
            }
            if tokens[0] == 2 {
                return Ok(symbols);
            }
            let (_, attention) = outputs
                .get("attention")
                .context("missing homr attention")?
                .try_extract_tensor::<f32>()?;
            if attention.len() != 2 || attention.iter().any(|value| !value.is_finite()) {
                bail!("invalid homr attention");
            }
            if let Some(symbol) = self.vocabulary.symbol(
                tokens,
                Some(attention.iter().map(|value| f64::from(*value)).collect()),
            ) {
                symbols.push(symbol);
            }
            previous = [
                tokens[0] as i64,
                tokens[1] as i64,
                tokens[2] as i64,
                tokens[4] as i64,
                tokens[5] as i64,
            ];
            cache = (0..CACHE_COUNT)
                .map(|index| {
                    outputs
                        .remove(&format!("cache_out{index}"))
                        .context("missing homr cache")
                })
                .collect::<Result<_>>()?;
        }
        bail!("homr decoder exceeded the maximum token count")
    }
}
