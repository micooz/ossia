//! Pinned MuScriptor model exports and installation paths.
use ossia_types::MuscriptorVariant;
use std::path::{Path, PathBuf};

pub const ADAPTER_VERSION: &str = "1";
pub const VARIANTS: [MuscriptorVariant; 3] = [
    MuscriptorVariant::SmallFp32,
    MuscriptorVariant::MediumInt4,
    MuscriptorVariant::MediumFp16,
];

/// Immutable model origin, download manifest and worker interface.
pub struct Model {
    pub repository: &'static str,
    pub revision: &'static str,
    pub directory: &'static str,
    pub worker: Option<&'static str>,
    pub files: &'static [(&'static str, u64, &'static str)],
}

pub fn model(variant: MuscriptorVariant) -> Model {
    match variant {
        MuscriptorVariant::MediumInt4 => Model {
            repository: "happyme531/muscriptor-medium-onnx",
            revision: "7d1a2cc14a335f3bbee445147286f215287ab2a4",
            directory: "onnx/w4a32_optimized",
            worker: None,
            files: &[
                (
                    "conditioner.onnx",
                    6_223_112,
                    "c1ea7895ade9760538f42f63110a782bcc1606dee89f2ee434db2251434a3c7d",
                ),
                (
                    "decoder.onnx",
                    79_814,
                    "74e1181288fa5205754e9661cbccafc5182d035beadd4412da1ecd00515c3de9",
                ),
                (
                    "decoder.onnx.data",
                    217_354_240,
                    "4bc6ac2807854632bacc0ef9b5e9e1871545e573194fe7fc197948730aa3c8ef",
                ),
            ],
        },
        MuscriptorVariant::SmallFp32 => Model {
            repository: "unifolia/muscriptor-small-onnx",
            revision: "15dd43dd431b7b12c0fb2f771bb57dea0cc2d7fa",
            directory: "",
            worker: Some("small-fp32"),
            files: &[
                (
                    "muscriptor-small-cond.onnx",
                    6_799_538,
                    "bfdd8edb30affe9f085cf145400cbd3b320822946468a42d88664d2cd1d91d6b",
                ),
                (
                    "muscriptor-small-lm.onnx",
                    405_211_928,
                    "88231c3343ecb11f8e3cba4dbf22835e7398122425025a5c00c60e4dfd2e1c66",
                ),
            ],
        },
        MuscriptorVariant::MediumFp16 => Model {
            repository: "happytunesai/muscriptor-medium-onnx",
            revision: "89d0c7a60707c5442cd68046c98f28dbf94e0dbd",
            directory: "",
            worker: Some("medium-fp16"),
            files: &[
                (
                    "frontend.onnx",
                    8_332_373,
                    "16cb0d7fbb48de0acf8e254af77af436d7dfadb730e44a23d0dc3fb88c345f3e",
                ),
                (
                    "decoder.onnx",
                    58_612,
                    "d2715d62f04e83bc55705b8220fecc73edee4cf45424619cb27ca2ca9045d551",
                ),
                (
                    "decoder.onnx.data",
                    626_089_984,
                    "f028d32fa0d231c7896a7c3db5f26c64311044b1c9502efe6f7dcd5b17083100",
                ),
            ],
        },
    }
}

pub fn model_dir(home: &Path, variant: MuscriptorVariant) -> PathBuf {
    crate::model_paths::audio(home, "muscriptor").join(model(variant).revision)
}

pub fn installed(home: &Path, variant: MuscriptorVariant) -> bool {
    crate::audio_models::supported()
        && model(variant).files.iter().all(|(name, size, _)| {
            std::fs::metadata(model_dir(home, variant).join(name))
                .is_ok_and(|m| m.is_file() && m.len() == *size)
        })
}
