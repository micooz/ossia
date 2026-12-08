//! Pinned MuScriptor model exports and installation paths.
use ossia_types::MuscriptorVariant;
use std::path::{Path, PathBuf};

pub const ADAPTER_VERSION: &str = "2";
pub const VARIANTS: [MuscriptorVariant; 3] = [
    MuscriptorVariant::SmallFp32,
    MuscriptorVariant::MediumFp16,
    MuscriptorVariant::MediumFp8,
];

/// Immutable model origin, download manifest and worker interface.
#[derive(Debug, Clone, Copy)]
pub struct Model {
    pub repository: &'static str,
    pub revision: &'static str,
    pub directory: &'static str,
    pub worker: Option<&'static str>,
    pub adapter_version: &'static str,
    pub variant_directory: bool,
    pub files: &'static [(&'static str, u64, &'static str)],
}

pub fn model(variant: MuscriptorVariant) -> Model {
    match variant {
        MuscriptorVariant::MediumInt4 => Model {
            repository: "happyme531/muscriptor-medium-onnx",
            revision: "7d1a2cc14a335f3bbee445147286f215287ab2a4",
            directory: "onnx/w4a32_optimized",
            worker: None,
            adapter_version: ADAPTER_VERSION,
            variant_directory: false,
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
            repository: "ossia-music/muscriptor-onnx",
            revision: "814800ba90dd65ea13d4af84814ad51c820a9a0a",
            directory: "",
            worker: Some("unified-small-fp32"),
            adapter_version: ADAPTER_VERSION,
            variant_directory: true,
            files: &[
                (
                    "small-conditioner.onnx",
                    6_779_526,
                    "a9bd52b8857555e49999e8c8d826e9cfdbf6a8dd765663fb71410d1ffe4ebdeb",
                ),
                (
                    "small-decoder-fp32.onnx",
                    405_205_710,
                    "df826801dc26f767080b190af5d2d6961aca20617306f75bc9a84d1a4a8aa237",
                ),
            ],
        },
        MuscriptorVariant::MediumFp16 => Model {
            repository: "ossia-music/muscriptor-onnx",
            revision: "814800ba90dd65ea13d4af84814ad51c820a9a0a",
            directory: "",
            worker: Some("unified-medium-fp16"),
            adapter_version: ADAPTER_VERSION,
            variant_directory: true,
            files: &[
                (
                    "medium-conditioner.onnx",
                    8_334_986,
                    "211f5d5cf75e46e39dace1174c3dc923c1de0fb94b43b5af091796ed50a0eae7",
                ),
                (
                    "medium-decoder-fp16.onnx",
                    613_140_981,
                    "cd56ffdaed50f793c9ed51be148f1516337f4aa40f8a3f61ed0163d0d638ca8e",
                ),
            ],
        },
        MuscriptorVariant::MediumFp8 => Model {
            repository: "ossia-music/muscriptor-onnx",
            revision: "814800ba90dd65ea13d4af84814ad51c820a9a0a",
            directory: "",
            worker: Some("unified-medium-fp8"),
            adapter_version: ADAPTER_VERSION,
            variant_directory: true,
            files: &[
                (
                    "medium-conditioner.onnx",
                    8_334_986,
                    "211f5d5cf75e46e39dace1174c3dc923c1de0fb94b43b5af091796ed50a0eae7",
                ),
                (
                    "medium-decoder-fp8.onnx",
                    312_146_310,
                    "317de63ddca17188c3b42b8994c412590d60fe1ebd18720cb0ed2f9166a22e81",
                ),
            ],
        },
    }
}

/// Compatible exports in preference order, ending with the download target.
pub fn releases(variant: MuscriptorVariant) -> Vec<Model> {
    let mut releases = match variant {
        MuscriptorVariant::SmallFp32 => vec![Model {
            repository: "unifolia/muscriptor-small-onnx",
            revision: "15dd43dd431b7b12c0fb2f771bb57dea0cc2d7fa",
            directory: "",
            worker: Some("small-fp32"),
            adapter_version: ADAPTER_VERSION,
            variant_directory: false,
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
        }],
        MuscriptorVariant::MediumFp16 => vec![Model {
            repository: "happytunesai/muscriptor-medium-onnx",
            revision: "89d0c7a60707c5442cd68046c98f28dbf94e0dbd",
            directory: "",
            worker: Some("medium-fp16"),
            adapter_version: ADAPTER_VERSION,
            variant_directory: false,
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
        }],
        _ => Vec::new(),
    };
    releases.push(model(variant));
    releases
}

pub fn release_dir(home: &Path, variant: MuscriptorVariant, model: &Model) -> PathBuf {
    let root = crate::model_paths::audio(home, "muscriptor").join(model.revision);
    if model.variant_directory {
        root.join(variant.id())
    } else {
        root
    }
}

pub fn installed_release(home: &Path, variant: MuscriptorVariant) -> Option<Model> {
    if !crate::audio_models::supported() {
        return None;
    }
    releases(variant).into_iter().rev().find(|model| {
        model.files.iter().all(|(name, size, _)| {
            std::fs::metadata(release_dir(home, variant, model).join(name))
                .is_ok_and(|m| m.is_file() && m.len() == *size)
        })
    })
}

pub fn active(home: &Path, variant: MuscriptorVariant) -> Model {
    installed_release(home, variant).unwrap_or_else(|| model(variant))
}

pub fn lease_name(variant: MuscriptorVariant) -> &'static str {
    match variant {
        MuscriptorVariant::SmallFp32 => "muscriptor-small-fp32",
        MuscriptorVariant::MediumInt4 => "muscriptor-medium-int4",
        MuscriptorVariant::MediumFp16 => "muscriptor-medium-fp16",
        MuscriptorVariant::MediumFp8 => "muscriptor-medium-fp8",
    }
}

pub fn model_dir(home: &Path, variant: MuscriptorVariant) -> PathBuf {
    release_dir(home, variant, &active(home, variant))
}

pub fn installed(home: &Path, variant: MuscriptorVariant) -> bool {
    installed_release(home, variant).is_some()
}
