use ossia_score::{
    midi_program_at, named_sample_instrument, parse_midi, program_sample_instrument,
    select_sample_instrument, SampleInstrument,
};

#[test]
fn recognizes_only_supported_names_and_programs() {
    assert_eq!(
        named_sample_instrument("尤克里里"),
        Some(SampleInstrument::Ukulele)
    );
    assert_eq!(
        named_sample_instrument("acoustic guitar (nylon)"),
        Some(SampleInstrument::Guitar)
    );
    assert_eq!(
        named_sample_instrument("Violin"),
        Some(SampleInstrument::Violin)
    );
    assert_eq!(
        named_sample_instrument("钢琴"),
        Some(SampleInstrument::Piano)
    );
    assert_eq!(named_sample_instrument("electric guitar"), None);
    assert_eq!(
        program_sample_instrument(24),
        Some(SampleInstrument::Guitar)
    );
    assert_eq!(
        program_sample_instrument(40),
        Some(SampleInstrument::Violin)
    );
    assert_eq!(program_sample_instrument(72), None);
    assert_eq!(
        select_sample_instrument(Some("Guitar"), Some(29)),
        SampleInstrument::Piano
    );
    assert_eq!(
        select_sample_instrument(Some("Guitar"), Some(40)),
        SampleInstrument::Violin
    );
    assert_eq!(
        select_sample_instrument(Some("Guitar"), None),
        SampleInstrument::Guitar
    );
    assert_eq!(
        select_sample_instrument(Some("ukulele"), Some(24)),
        SampleInstrument::Ukulele
    );
}

#[test]
fn chamber_instruments_resolve_by_name_and_program_without_changing_other_banks() {
    for (program, names, key) in [
        (42, ["Cello", "大提琴", "violoncello"], "cello"),
        (73, ["Flute", "长笛", " FLUTE "], "flute"),
    ] {
        let bank = program_sample_instrument(program).unwrap();
        assert_eq!(bank.catalog_key(), key);
        assert_eq!(select_sample_instrument(Some("Piano"), Some(program)), bank);
        for name in names {
            assert_eq!(named_sample_instrument(name), Some(bank));
            assert_eq!(select_sample_instrument(Some(name), None), bank);
        }
        assert!(bank.compatible_with(SampleInstrument::Violin));
        assert!(!bank.compatible_with(SampleInstrument::Drums));
    }
    for other in [41, 43, 72, 74, 75] {
        assert_eq!(program_sample_instrument(other), None);
    }
}

#[test]
fn program_lookup_observes_channel_and_time() {
    let track = [0, 0xc1, 24, 12, 0xc1, 40, 0, 0xc2, 0, 0, 0xff, 0x2f, 0];
    let mut bytes = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk".to_vec();
    bytes.extend_from_slice(&(track.len() as u32).to_be_bytes());
    bytes.extend_from_slice(&track);
    let midi = parse_midi(&bytes).unwrap();
    assert_eq!(midi_program_at(&midi, 1, 11), Some(24));
    assert_eq!(midi_program_at(&midi, 1, 12), Some(40));
    assert_eq!(midi_program_at(&midi, 2, 11), None);
    assert_eq!(midi_program_at(&midi, 2, 12), Some(0));
}

#[test]
fn playback_and_notation_agree_on_all_melodic_programs() {
    for program in 0..=127 {
        let instrument = ossia_types::NotationInstrument::from_program(program).unwrap();
        let name = instrument.name().unwrap();
        assert_eq!(
            select_sample_instrument(Some(name), Some(program)),
            instrument.sample().unwrap_or_default(),
            "GM {program} ({name})"
        );
    }
}
