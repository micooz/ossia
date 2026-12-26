use super::*;
use serde_json::Value;

#[test]
fn an_os_open_is_exactly_one_argument() {
    let url = "ossia://import/canon";
    assert_eq!(argument([url.into()].into_iter()).as_deref(), Some(url));
    assert!(argument([url.into(), "serve".into()].into_iter()).is_none());
    assert!(argument(["serve".into()].into_iter()).is_none());
    assert!(argument(["https://ossia.apporz.com/test".into()].into_iter()).is_none());
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("钢琴 谱.ossia");
    let file = argument([path.clone().into_os_string()].into_iter()).unwrap();
    assert_eq!(Url::parse(&file).unwrap().to_file_path().unwrap(), path);
    assert!(argument([root.path().join("score.ly").into_os_string()].into_iter()).is_none());
}

#[test]
fn files_require_embedded_source_and_http_rejects_it() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("canon.ossia");
    let mut package =
        json!({"v":1,"slug":"canon-in-d","revision":"a".repeat(64),"snapshot":{"zoom":2}});
    std::fs::write(&path, gzip(package.to_string().as_bytes())).unwrap();
    assert!(read_package(path.clone()).is_err());
    let offline = include_bytes!("../../../../../tests/fixtures/contracts/website-score.json");
    std::fs::write(&path, offline).unwrap();
    assert!(read_package(path.clone()).is_err());
    std::fs::write(&path, gzip(offline)).unwrap();
    assert!(read_package(path).is_ok());
    assert!(Package::decode(offline).is_err());
    let mut forged: Value = serde_json::from_slice(offline).unwrap();
    forged["v"] = json!(2);
    assert!(
        Package::decode_file(&gzip(&serde_json::to_vec(&forged).unwrap()), MAX_FILE_BYTES).is_err()
    );
    package["source"] = json!("not a supported field");
    assert!(Package::decode(package.to_string().as_bytes()).is_err());
    package.as_object_mut().unwrap().remove("source");
    package["v"] = json!(2);
    assert!(Package::decode(package.to_string().as_bytes()).is_err());
    for invalid in ["A", "a--b", "a-", "-a", "a/../b", ""] {
        assert!(!valid_score(invalid, &"a".repeat(64)));
    }
}

#[test]
fn desktop_keeps_the_published_practice_snapshot_intact() {
    let bytes = include_bytes!("../../../../../tests/fixtures/contracts/website-import.json");
    let expected: Value = serde_json::from_slice(bytes).unwrap();
    let decoded = Package::decode(bytes).unwrap();
    assert_eq!(decoded.slug, expected["slug"]);
    assert_eq!(decoded.revision, expected["revision"]);
    assert_eq!(decoded.snapshot, expected["snapshot"]);
    assert_eq!(decoded.snapshot["tempo"]["rate"], 0.75);
    assert_eq!(decoded.snapshot["loop"]["last"], json!([1, 2, 2]));
}

fn gzip(input: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    encoder.write_all(input).unwrap();
    encoder.finish().unwrap()
}

#[test]
fn gzip_offline_score_preserves_data_and_rejects_invalid_streams() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("practice.ossia");
    let bytes = include_bytes!("../../../../../tests/fixtures/contracts/website-score.json");
    let expected: Value = serde_json::from_slice(bytes).unwrap();
    let compressed = gzip(bytes);
    let read = |data: &[u8]| {
        std::fs::write(&path, data).unwrap();
        read_package(path.clone())
    };
    assert!(Package::decode_file(&compressed, bytes.len() - 1).is_err());
    assert!(Package::decode_file(&compressed, bytes.len()).is_ok());
    let package = read(&compressed).unwrap();
    assert_eq!(package.embedded.unwrap(), expected["embedded"]);
    assert_eq!(package.snapshot, expected["snapshot"]);
    assert!(Package::decode(&compressed).is_err());
    assert!(read(&compressed[..compressed.len() - 1]).is_err());
    let mut corrupt = compressed.clone();
    let crc = corrupt.len() - 8;
    corrupt[crc] ^= 1;
    assert!(read(&corrupt).is_err());
    assert!(read(&[compressed.as_slice(), b"extra"].concat()).is_err());
    assert!(read(&[compressed.as_slice(), compressed.as_slice()].concat()).is_err());
}
