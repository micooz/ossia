use super::*;
use serde_json::json;

#[test]
fn boundaries_and_paths() {
    let channel = json!({"startsAt":2,"expiresAt":4});
    assert!(!active(&channel, 1));
    assert!(active(&channel, 2));
    assert!(!active(&channel, 4));
    assert!(active(&json!({}), 4));
    for path in ["../a", "https://other.example/qr.png", "images/../key.png"] {
        assert!(image_path(&json!({"image":path})).is_err());
    }
    assert!(bounded(&b"1234"[..], 3).is_err());
}

#[test]
fn verify_and_filter() {
    use ring::signature::{Ed25519KeyPair, KeyPair};
    let signer = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
    let signed = |channels: Value| {
        let payload = json!({"schemaVersion":1,"revision":1,"channels":channels}).to_string();
        let signature = signer.sign(payload.as_bytes());
        serde_json::to_vec(&json!({"payload":STANDARD.encode(payload),"signature":STANDARD.encode(signature.as_ref())})).unwrap()
    };
    let key = signer.public_key().as_ref();
    let bytes = signed(json!([{"type":"unknown"}]));
    assert!(decode(&bytes, key).unwrap().channels.is_empty());
    assert!(verified(&bytes).is_err());
    assert!(decode(&signed(json!([{"type":"link","id":"bad","title":{"en-US":"a","zh-CN":"b"},"label":"bad","url":"file:///tmp"}])),key).is_err());
}

#[test]
#[ignore = "requires a signed publication directory in OSSIA_COMMUNITY_BUNDLE"]
fn publication() {
    let root = std::path::PathBuf::from(std::env::var_os("OSSIA_COMMUNITY_BUNDLE").unwrap());
    let service = Community {
        cache: root,
        origin: "https://invalid.invalid",
    };
    let channels = service.channels(false).unwrap();
    for channel in channels
        .iter()
        .filter(|ch| ch["type"] == "qrcode" && active(ch, now()))
    {
        let url = service.qrcode(channel["id"].as_str().unwrap()).unwrap();
        assert!(url.starts_with("data:image/png;base64,iVBOR"));
    }
}

#[test]
fn cache_is_separated_by_source_and_corruption_is_detected() {
    let tmp = tempfile::tempdir().unwrap();
    let github = Community::new(tmp.path(), UpdateSource::Github);
    let mirror = Community::new(tmp.path(), UpdateSource::Ossia);
    assert_ne!(github.origin, mirror.origin);
    let file = github.cache.join(MANIFEST);
    save(&file, b"invalid").unwrap();
    assert!(github.cached().is_err());
    assert!(!mirror.cache.join(MANIFEST).exists());
    save(&file, b"replacement").unwrap();
    assert_eq!(fs::read(file).unwrap(), b"replacement");
    let path = "images/ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad.png";
    assert!(matches_image(path, b"abc"));
    assert!(!matches_image(path, b"abd"));
}

#[test]
fn shared_link_contract() {
    use ring::signature::{Ed25519KeyPair, KeyPair};
    let signer = Ed25519KeyPair::from_seed_unchecked(&[9; 32]).unwrap();
    let cases: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/contracts/community.json"
    ))
    .unwrap();
    for kind in ["valid", "invalid"] {
        for patch in cases[kind].as_array().unwrap() {
            let mut channel = cases["base"].clone();
            channel
                .as_object_mut()
                .unwrap()
                .extend(patch.as_object().unwrap().clone());
            let payload = json!({"schemaVersion":1,"revision":1,"channels":[channel]}).to_string();
            let bytes = serde_json::to_vec(&json!({
                "payload":STANDARD.encode(&payload),
                "signature":STANDARD.encode(signer.sign(payload.as_bytes()).as_ref())
            }))
            .unwrap();
            assert_eq!(
                decode(&bytes, signer.public_key().as_ref()).is_ok(),
                kind == "valid",
                "{patch}"
            );
        }
    }
}
