use super::unsupported_features;

#[test]
fn reports_observed_missing_musicxml_notation() {
    let xml = include_bytes!("../../../tests/fixtures/musicxml-conversion/expressions.musicxml");
    assert_eq!(
        unsupported_features(xml, &crate::RunContext::default()).unwrap(),
        [
            "articulations",
            "dynamics",
            "pedal markings",
            "repeats",
            "slurs"
        ]
    );
}

#[test]
fn ignores_similar_text_and_reads_namespaced_elements() {
    let xml = br#"<score-partwise xmlns:m="urn:test"><credit><words>slur pedal</words></credit><m:slur type="start"/></score-partwise>"#;
    assert_eq!(
        unsupported_features(xml, &crate::RunContext::default()).unwrap(),
        ["slurs"]
    );
}
