//! Pinned MuScriptor model exports and installation paths.
use ossia_types::MuscriptorVariant;
use std::path::{Path, PathBuf};

pub const ADAPTER_VERSION: &str = "1";
pub const VARIANTS: [MuscriptorVariant; 3] = [
    MuscriptorVariant::SmallFp32,
    MuscriptorVariant::MediumFp16,
    MuscriptorVariant::MediumFp8,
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
            repository: "ossia-music/muscriptor-onnx",
            revision: "814800ba90dd65ea13d4af84814ad51c820a9a0a",
            directory: "",
            worker: Some("unified-small-fp32"),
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

pub fn model_dir(home: &Path, variant: MuscriptorVariant) -> PathBuf {
    let root = crate::model_paths::audio(home, "muscriptor").join(model(variant).revision);
    if variant == MuscriptorVariant::MediumInt4 {
        root
    } else {
        root.join(variant.id())
    }
}

pub fn installed(home: &Path, variant: MuscriptorVariant) -> bool {
    crate::audio_models::supported()
        && model(variant).files.iter().all(|(name, size, _)| {
            std::fs::metadata(model_dir(home, variant).join(name))
                .is_ok_and(|m| m.is_file() && m.len() == *size)
        })
}
