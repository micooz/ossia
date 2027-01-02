use super::*;

#[test]
fn accepts_desktop_and_score_routes_only() {
    let base = "http://192.168.1.22:2390";
    for url in [
        base.to_owned(),
        format!("{base}/"),
        format!("{base}/scores?documentId={}", DocumentId::new()),
    ] {
        assert_eq!(address(&url).unwrap().to_string(), "192.168.1.22:2390");
    }
    for url in [
        "file:///",
        "http://localhost:3000",
        "http://127.0.0.1:2000",
        "http://192.168.2.1:1234//",
        "http://192.168.2.1:1234/other",
        "http://8.8.8.8:1234",
        "http://user:password@192.168.1.1:3000",
    ] {
        assert!(address(url).is_err(), "{url}");
    }
}

#[test]
fn pairing_checks_both_challenges_the_root_and_the_six_digit_code() {
    use serde_json::json;
    let id = Uuid::parse_str("0863ce8a-8f17-4025-a45b-a74d48f75e72").unwrap();
    let nonce = Uuid::parse_str("c9ef4054-c03d-4bc5-bbec-89bcd2b1c135").unwrap();
    let mut probe = Probe {
        root: "root".into(),
        host: "192.168.1.20:5678".parse().unwrap(),
        info: LibraryInfo {
            library_id: Uuid::new_v4(),
            name: "Test".into(),
            address: "http://192.168.1.20:5678".into(),
            authorized: false,
        },
    };
    let response = json!({"nonce":nonce,"requestId":id,"code":"015786"});
    assert_eq!(Probe::challenge(&response).unwrap(), nonce);
    for value in [
        json!({}),
        json!({"nonce":Uuid::nil()}),
        json!({"nonce":"unexpected"}),
    ] {
        assert_eq!(Probe::challenge(&value), Err(Error::Corrupt));
    }
    assert_eq!(probe.confirm(id, nonce, &response).unwrap().code, "015786");
    let mut tampered = response.clone();
    tampered["code"] = json!("15786");
    for (client, server, reply) in [
        (id, nonce, &tampered),
        (id, Uuid::new_v4(), &response),
        (Uuid::new_v4(), nonce, &response),
    ] {
        assert!(matches!(
            probe.confirm(client, server, reply),
            Err(Error::SourceChanged)
        ));
    }
    probe.root = "other".into();
    assert!(matches!(
        probe.confirm(id, nonce, &response),
        Err(Error::SourceChanged)
    ));
}
