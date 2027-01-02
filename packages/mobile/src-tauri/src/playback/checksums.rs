//! Build-time pins for the sound mappings and recordings supported by this reader.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{env, fmt::Write, fs, path::Path};

#[path = "mapping.rs"]
mod mapping;

fn digest(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        write!(&mut output, "{byte:02x}").unwrap();
    }
    output
}

/// Include digests only. The app fetches enabled recordings from the score's own source.
pub fn generate() {
    let root = Path::new("../../../resources/audio");
    let lock = Path::new("../../../scripts/audio/sounds.json");
    println!("cargo:rerun-if-changed={}", lock.display());
    println!("cargo:rerun-if-changed={}", root.display());
    let releases: Vec<Value> = serde_json::from_slice(&fs::read(lock).unwrap()).unwrap();
    let mut catalog: Value =
        serde_json::from_slice(&fs::read(root.join("manifest.json")).unwrap()).unwrap();
    mapping::canonicalize(&mut catalog);
    let mut pins = json!({});
    for (id, bank) in catalog["instruments"].as_object().unwrap() {
        let mut files = json!({});
        for sample in bank["samples"].as_array().unwrap() {
            let name = sample["mp3"].as_str().expect("MP3 sample path");
            let folder = if id == "piano" { "salamander" } else { id };
            assert!(
                name.split_once('/').is_some_and(|(dir, file)| {
                    dir == folder
                        && file.ends_with(".mp3")
                        && !file.contains("..")
                        && file
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
                }),
                "invalid sample path: {name}"
            );
            let bytes = fs::read(root.join(name)).unwrap();
            assert!(!bytes.is_empty(), "empty sample: {name}");
            files[name] = json!({
                "sha256": digest(&bytes),
                "bytes": bytes.len(),
            });
        }
        let revision = (id != "piano").then(|| {
            releases
                .iter()
                .rfind(|r| r["id"] == *id)
                .expect("managed sound revision")["revision"]
                .as_str()
                .unwrap()
        });
        pins[id] = json!({
            "mapping": digest(&serde_json::to_vec(bank).unwrap()),
            "revision": revision,
            "files": files,
        });
    }
    let out = env::var_os("OUT_DIR").unwrap();
    fs::write(
        Path::new(&out).join("sample-pins.json"),
        serde_json::to_vec(&pins).unwrap(),
    )
    .unwrap();
}
