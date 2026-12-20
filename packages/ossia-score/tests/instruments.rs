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
    assert_eq!(program_sample_instrument(74), None);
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
    for other in [10, 15, 32, 44, 45, 50, 59, 61, 69, 74, 75] {
        assert_eq!(program_sample_instrument(other), None);
    }
}

#[test]
fn orchestral_sounds_match_concert_programs_and_localized_names() {
    for (program, key, label) in [
        (8, "celesta", "钢片琴"),
        (9, "glockenspiel", "钟琴"),
        (11, "vibraphone", "颤音琴"),
        (12, "marimba", "马林巴琴"),
        (13, "xylophone", "木琴"),
        (14, "tubularbells", "管钟"),
        (41, "viola", "中提琴"),
        (43, "contrabass", "低音提琴"),
        (46, "harp", "竖琴"),
        (47, "timpani", "定音鼓"),
        (48, "strings", "弦乐合奏"),
        (49, "strings", "弦乐合奏"),
        (56, "trumpet", "小号"),
        (57, "trombone", "长号"),
        (58, "tuba", "大号"),
        (60, "horn", "圆号"),
        (68, "oboe", "双簧管"),
        (70, "bassoon", "大管"),
        (71, "clarinet", "单簧管"),
        (72, "piccolo", "短笛"),
    ] {
        let bank = program_sample_instrument(program).expect(key);
        assert_eq!(bank.catalog_key(), key);
        for name in [key, label, ossia_types::gm_program_name(program).unwrap()] {
            assert_eq!(named_sample_instrument(name), Some(bank), "{name}");
        }
        assert_eq!(select_sample_instrument(Some("Piano"), Some(program)), bank);
        assert!(SampleInstrument::ALL.contains(&bank));
        assert!(!bank.is_keyed());
        assert_eq!(
            ossia_types::NotationInstrument::from_midi(9, Some(program))
                .unwrap()
                .sample(),
            Some(SampleInstrument::Drums)
        );
    }
    assert_eq!(
        named_sample_instrument("Double Bass"),
        program_sample_instrument(43)
    );
    assert_eq!(
        named_sample_instrument("巴松管"),
        program_sample_instrument(70)
    );
    assert_eq!(named_sample_instrument("English horn"), None);
    assert_eq!(named_sample_instrument("bass"), None);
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
fn chinese_instruments_resolve_by_name_and_gm_fallbacks() {
    for (bank, key, names, fallbacks) in [
        (
            SampleInstrument::Erhu,
            "erhu",
            &["Erhu", "erhu", "二胡"][..],
            &[40u8, 110][..],
        ),
        (
            SampleInstrument::Guzheng,
            "guzheng",
            &["Guzheng", "zheng", "古筝"][..],
            &[46u8, 107][..],
        ),
    ] {
        assert_eq!(bank.catalog_key(), key);
        assert!(SampleInstrument::ALL.contains(&bank));
        assert!(!bank.is_keyed());
        assert!(bank.compatible_with(SampleInstrument::Violin));
        assert!(!bank.compatible_with(SampleInstrument::Drums));
        for &name in names {
            assert_eq!(named_sample_instrument(name), Some(bank), "{name}");
            assert_eq!(select_sample_instrument(Some(name), None), bank, "{name}");
            for &program in fallbacks {
                assert_eq!(
                    select_sample_instrument(Some(name), Some(program)),
                    bank,
                    "{name} with GM {program}"
                );
            }
            // Explicit unrelated GM programs still take precedence over the label.
            assert_eq!(
                select_sample_instrument(Some(name), Some(42)),
                SampleInstrument::Cello,
                "{name} overridden by cello"
            );
        }
    }
    // Generic GM programs without an explicit Chinese label do not hijack other instruments.
    assert_eq!(
        select_sample_instrument(Some("fiddle"), Some(110)),
        SampleInstrument::Piano
    );
    assert_eq!(
        select_sample_instrument(Some("koto"), Some(107)),
        SampleInstrument::Piano
    );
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
