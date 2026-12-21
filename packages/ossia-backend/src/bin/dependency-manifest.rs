use ossia_backend::{
    audiveris, basic_pitch, beat_this, copisteria, dettato, duet, homr, mobimml_piano, muscriptor,
    ocr_data, realesrgan, rosvot, scnet, transkun,
};
use ossia_types::{AudiverisLanguage, RealEsrganVariant};
use serde_json::{json, Value};

fn main() {
    let mut entries: Vec<Value> = Vec::new();
    for model in homr::models() {
        entries.push(json!({"group":"homr", "path":homr::archive_path(model), "url":homr::archive_url(model), "size":model.archive_size, "sha256":model.archive_sha256}));
    }
    let version = audiveris::TARGET_VERSION;
    for &(suffix, size, sha256) in audiveris::INSTALLERS {
        let name = format!("Audiveris-{version}-{suffix}");
        entries.push(json!({"group":"audiveris", "path":format!("audiveris/{version}/{name}"), "url":format!("https://github.com/Audiveris/audiveris/releases/download/{version}/{name}"), "size":size, "sha256":sha256}));
    }
    let release = ocr_data::target();
    let realesrgan_target = realesrgan::target();
    for model in [RealEsrganVariant::Fp32, RealEsrganVariant::X4Fp32] {
        let (name, size, sha256) = realesrgan::file(model);
        entries.push(json!({"group":"realesrgan", "path":format!("realesrgan/{}/{}/{name}", realesrgan_target.repository, realesrgan_target.revision), "url":format!("https://huggingface.co/{}/resolve/{}/{name}", realesrgan_target.repository, realesrgan_target.revision), "size":size, "sha256":sha256}));
    }
    let beat_target = beat_this::target();
    for &(name, size, sha256) in beat_target.files {
        entries.push(json!({"group":"beat-this", "path":format!("beat-this/{}/{}/{}", beat_target.repository, beat_target.revision, name), "url":format!("https://huggingface.co/{}/resolve/{}/{}", beat_target.repository, beat_target.revision, name), "size":size, "sha256":sha256}));
    }
    let duet_target = duet::target();
    for &(name, size, sha256) in duet_target.files {
        entries.push(json!({"group":"duet", "path":format!("duet/{}/{}/{}",duet_target.repository,duet_target.revision,name), "url":format!("https://huggingface.co/{}/resolve/{}/{}",duet_target.repository,duet_target.revision,name), "size":size,"sha256":sha256}));
    }
    let dettato_target = dettato::target();
    for &(name, size, sha256) in dettato_target.files {
        entries.push(json!({"group":"dettato", "path":format!("dettato/{}/{}/{}",dettato_target.repository,dettato_target.revision,name), "url":format!("https://huggingface.co/{}/resolve/{}/{}",dettato_target.repository,dettato_target.revision,name), "size":size,"sha256":sha256}));
    }
    let scnet_target = scnet::target();
    for &(name, size, sha256) in scnet_target.files {
        entries.push(json!({"group":"scnet", "path":format!("scnet/{}/{}/{}",scnet_target.repository,scnet_target.revision,name), "url":format!("https://huggingface.co/{}/resolve/{}/{}",scnet_target.repository,scnet_target.revision,name), "size":size,"sha256":sha256}));
    }
    let transkun_target = transkun::target();
    for &(name, size, sha256) in transkun_target.files {
        entries.push(json!({"group":"transkun", "path":format!("transkun/{}/{}/{}",transkun_target.repository,transkun_target.revision,name), "url":format!("https://huggingface.co/{}/resolve/{}/{}",transkun_target.repository,transkun_target.revision,name), "size":size,"sha256":sha256}));
    }
    let basic_pitch_target = basic_pitch::target();
    for &(name, size, sha256) in basic_pitch_target.files {
        entries.push(json!({"group":"basic-pitch", "path":format!("basic-pitch/{}/{}/{}",basic_pitch_target.repository,basic_pitch_target.revision,name), "url":format!("https://huggingface.co/{}/resolve/{}/{}",basic_pitch_target.repository,basic_pitch_target.revision,name), "size":size,"sha256":sha256}));
    }
    let rosvot_target = rosvot::target();
    for &(name, size, sha256) in rosvot_target.files {
        entries.push(json!({"group":"rosvot", "path":format!("rosvot/{}/{}/{}",rosvot_target.repository,rosvot_target.revision,name), "url":format!("https://huggingface.co/{}/resolve/{}/{}",rosvot_target.repository,rosvot_target.revision,name), "size":size,"sha256":sha256}));
    }
    let piano = mobimml_piano::target();
    entries.push(json!({"group":"mobimml-piano", "path":format!("mobimml-piano/{}/{}/{}", piano.repository, piano.revision, piano.filename), "url":format!("https://huggingface.co/{}/resolve/{}/{}", piano.repository, piano.revision, piano.filename), "size":piano.size, "sha256":piano.sha256}));
    let copisteria_target = copisteria::target();
    for &(name, size, sha256) in copisteria_target.files {
        entries.push(json!({"group":"copisteria", "path":format!("copisteria/{}/{}/{name}", copisteria_target.repository, copisteria_target.revision), "url":format!("https://huggingface.co/{}/resolve/{}/{name}", copisteria_target.repository, copisteria_target.revision), "size":size, "sha256":sha256}));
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
