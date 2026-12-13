use super::*;

#[test]
fn groups_and_token_mask_follow_selected_instruments() {
    let c = InstrumentCondition::parse(Some(&r#"["violin","drums"]"#.into()))
        .unwrap()
        .unwrap();
    assert_eq!(c.groups, [9, 36]);
    let mut violin = None;
    let mut piano = None;
    let mut drum = None;
    for id in 0..tokenizer::VOCAB_SIZE {
        match tokenizer::decode_token(id as u32) {
            Some(Event::Program(40)) => violin = Some(id),
            Some(Event::Program(0)) => piano = Some(id),
            Some(Event::Drum(36)) => drum = Some(id),
            _ => {}
        }
    }
    assert!(c.allows(violin.unwrap()));
    assert!(!c.allows(piano.unwrap()));
    assert!(c.allows(drum.unwrap()));
    assert_eq!(c.single_program(), Some(40));
    let ensemble = InstrumentCondition::parse(Some(&r#"["violin","acoustic_piano"]"#.into()))
        .unwrap()
        .unwrap();
    assert_eq!(ensemble.single_program(), None);
    let piano = InstrumentCondition::parse(Some(&r#"["acoustic_piano"]"#.into()))
        .unwrap()
        .unwrap();
    assert_eq!(piano.single_program(), Some(0));
    let drums = InstrumentCondition::parse(Some(&r#"["drums"]"#.into()))
        .unwrap()
        .unwrap();
    assert_eq!(drums.single_program(), None);
    assert!(drums.allows(drum.unwrap()));
    assert!(!drums.allows(1064)); // melodic pitch 60
    assert!(c.allows(1064));
    assert!(drums.allows(1133)); // velocity
    assert!(InstrumentCondition::parse(Some(&r#"["unknown"]"#.into())).is_err());
    assert!(InstrumentCondition::parse(Some(&"[]".into())).is_err());
}
