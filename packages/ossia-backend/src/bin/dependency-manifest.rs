use ossia_backend::{
    audiveris, beat_this, copisteria, mobimml_piano, muscriptor, ocr_data, realesrgan,
};
use ossia_types::{AudiverisLanguage, RealEsrganVariant};
use serde_json::{json, Value};

fn main() {
    let mut entries: Vec<Value> = Vec::new();
    let version = audiveris::TARGET_VERSION;
    for &(suffix, size, sha256) in audiveris::INSTALLERS {
        let name = format!("Audiveris-{version}-{suffix}");
        entries.push(json!({"group":"audiveris", "path":format!("audiveris/{version}/{name}"), "url":format!("https://github.com/Audiveris/audiveris/releases/download/{version}/{name}"), "size":size, "sha256":sha256}));
    }
    let release = ocr_data::target();
    for model in [RealEsrganVariant::Fp32, RealEsrganVariant::X4Fp32] {
        let (name, size, sha256) = realesrgan::file(model);
        entries.push(json!({"group":"realesrgan", "path":format!("realesrgan/{}/{}/{name}", realesrgan::REPOSITORY, realesrgan::REVISION), "url":format!("https://huggingface.co/{}/resolve/{}/{name}", realesrgan::REPOSITORY, realesrgan::REVISION), "size":size, "sha256":sha256}));
    }
    for (name, size, sha256) in beat_this::FILES {
        entries.push(json!({"group":"beat-this", "path":format!("beat-this/{}/{}/{}", beat_this::REPOSITORY, beat_this::REVISION, name), "url":format!("https://huggingface.co/{}/resolve/{}/{}", beat_this::REPOSITORY, beat_this::REVISION, name), "size":size, "sha256":sha256}));
    }
    entries.push(json!({"group":"mobimml-piano", "path":format!("mobimml-piano/{}/{}/{}", mobimml_piano::REPOSITORY, mobimml_piano::REVISION, mobimml_piano::FILENAME), "url":format!("https://huggingface.co/{}/resolve/{}/{}", mobimml_piano::REPOSITORY, mobimml_piano::REVISION, mobimml_piano::FILENAME), "size":mobimml_piano::SIZE, "sha256":mobimml_piano::SHA256}));
    for (name, size, sha256) in copisteria::FILES {
        entries.push(json!({"group":"copisteria", "path":format!("copisteria/{}/{}/{name}", copisteria::REPOSITORY, copisteria::REVISION), "url":format!("https://huggingface.co/{}/resolve/{}/{name}", copisteria::REPOSITORY, copisteria::REVISION), "size":size, "sha256":sha256}));
    }
    for language in [AudiverisLanguage::Eng, AudiverisLanguage::ChiSim] {
        let code = ocr_data::code(language);
        let (size, sha256) = ocr_data::metadata(release, language);
        entries.push(json!({"group":"tessdata", "path":format!("tessdata/{}/{code}.traineddata", release.version), "url":format!("https://raw.githubusercontent.com/tesseract-ocr/tessdata/{}/{code}.traineddata", release.version), "size":size, "sha256":sha256}));
    }
    let mut muscriptor_paths = std::collections::HashMap::new();
    for variant in muscriptor::VARIANTS {
        let model = muscriptor::model(variant);
        for &(name, size, sha256) in model.files {
            let dir = format!(
                "{}/{}/{}",
                model.repository, model.revision, model.directory
            );
            let path = format!("muscriptor/{}/{name}", dir.trim_end_matches('/'));
            if let Some(previous) = muscriptor_paths.insert(path.clone(), (size, sha256)) {
                assert_eq!(
                    previous,
                    (size, sha256),
                    "conflicting MuScriptor artifact metadata"
                );
                continue;
            }
            entries.push(json!({"group":format!("muscriptor/{}", model.repository), "path":path, "url":format!("https://huggingface.co/{}/resolve/{}/{name}", model.repository, format!("{}/{}", model.revision, model.directory).trim_end_matches('/')), "size":size, "sha256":sha256}));
        }
    }
    println!("{}", serde_json::to_string_pretty(&entries).unwrap());
}
