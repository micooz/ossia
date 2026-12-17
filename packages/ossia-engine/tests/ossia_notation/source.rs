use super::*;

#[test]
fn piano_pedal_reaches_both_staves_with_beam_settings() {
    let source = r#"\score { << \new PianoStaff <<
        \new Staff = Upper \with { \autoBeamOff } { << { c'1 } >> << { d'1 } >> }
        \new Staff = Lower \with { \autoBeamOff } { << { c1 } >> << { d1 } >> }
    >> >> }"#;
    let result = set_instruments_and_pedal(
        source.into(),
        &[NotationInstrument::Piano],
        &[PedalPart {
            events: vec![(0, true), (8 * PEDAL_TICKS_PER_QUARTER, false)],
            staves: [true, true],
        }],
    )
    .unwrap();
    for staff in result.split("\\new Staff = ").skip(1) {
        assert!(staff.contains("\\autoBeamOff"));
        assert!(staff.contains("acoustic grand"));
        assert!(staff.contains("{ <<") && staff.contains(">> } >>"));
        assert!(staff.find("\\sustainOff").unwrap() < staff.find("{ <<").unwrap());
        assert_eq!(staff.matches("\\sustainOn").count(), 1);
        assert_eq!(staff.matches("\\sustainOff").count(), 1);
    }
    assert_eq!(result.matches("\\omit Staff.SustainPedal").count(), 1);
}

#[test]
fn drumstaff_keeps_its_own_midi_channel_and_implicit_clef() {
    let source = r#"\score { << \new DrumStaff \drummode { bd4 sn hh hh } >> }"#;
    let kit = PedalPart {
        events: vec![],
        staves: [true, false],
    };
    let source =
        set_instruments_and_pedal(source.into(), &[NotationInstrument::Drums], &[kit]).unwrap();
    let source = set_playback_tempos(source, &[(0, 100.), (960, 110.)], 0).unwrap();
    assert!(source.contains("\\tempo 4 = 100"));
    assert!(source.contains("\\tempo 4 = 110"));
    assert!(!source.contains("midiInstrument"));
}
