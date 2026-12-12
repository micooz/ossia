use super::*;

impl Instrument {
    pub(crate) fn kind(&self) -> &str {
        self.kind.class
    }
    pub(crate) fn abbreviation(&self) -> Option<&str> {
        self.abbreviation.as_deref()
    }
    pub(crate) fn sound(&self) -> Option<&str> {
        self.sound.as_deref()
    }
    pub(crate) fn percussion_pitch(&self) -> Option<u8> {
        self.percussion_pitch
    }
}

#[test]
fn percussion_keys_with_a_shared_class_keep_the_specific_drum() {
    let muted = for_percussion_key(62).unwrap();
    let open = for_percussion_key(63).unwrap();
    assert_eq!(muted.kind(), open.kind());
    assert_eq!(muted.percussion_pitch(), Some(62));
    assert_eq!(open.percussion_pitch(), Some(63));
}

#[test]
fn transposing_instruments_use_the_key_in_the_part_name() {
    for (name, expected) in [("Clarinet in A", "m-3"), ("Horn in F", "P-5")] {
        let instrument = Instrument::from_name(name).unwrap();
        assert_eq!(
            instrument.transposition().unwrap().directed_name(),
            expected
        );
    }
}

#[test]
fn a_specific_multiword_instrument_wins_over_its_family_name() {
    let bass = Instrument::from_name("Bass Clarinet").unwrap();
    assert_eq!(bass.kind(), "BassClarinet");
    assert!(bass.is_a("Clarinet"));
    assert!(bass.is_a("WoodwindInstrument"));
    assert_eq!(bass.transposition().unwrap().directed_name(), "M-9");
    assert_eq!(
        Instrument::from_name("English Horn").unwrap().kind(),
        "EnglishHorn"
    );
    assert!(matches!(
        Instrument::from_name("P1"),
        Err(Error::Instrument(_))
    ));
}

#[test]
fn every_midi_program_retains_its_number_even_when_programs_share_a_class() {
    for program in 0..=127 {
        let instrument = Instrument::from_midi_program(program).unwrap();
        assert_eq!(instrument.midi_program(), Some(program));
    }
    assert_eq!(Instrument::from_midi_program(1).unwrap().kind(), "Piano");
    assert_eq!(
        Instrument::from_midi_program(127).unwrap().kind(),
        "Sampler"
    );
    assert!(Instrument::from_midi_program(128).is_err());
}

#[test]
fn named_percussion_sounds_and_drum_classes_cover_the_general_midi_range() {
    for key in 27..=87 {
        let drum = for_percussion_key(key).unwrap();
        assert_eq!(drum.percussion_pitch(), Some(key));
    }
    assert_eq!(
        for_percussion_key(39).unwrap().best_name(),
        Some("Hand Clap")
    );
    for key in [26, 88] {
        assert!(for_percussion_key(key).is_err());
    }
}

#[test]
fn instrument_names_match_accented_phrases_and_later_equal_length_names() {
    for (name, class) in [
        ("I. Tambor metálico de Trinidad y Tobago solo", "SteelDrum"),
        ("Flute, Violin", "Violin"),
        ("Klavier", "Piano"),
        ("  Bass   Clarinet  ", "BassClarinet"),
    ] {
        let instrument = Instrument::from_name(name).unwrap();
        assert_eq!(instrument.kind(), class, "{name}");
        assert_eq!(instrument.best_name(), Some(name));
    }
}

#[test]
fn transposition_uses_the_first_recognized_key_for_the_selected_instrument() {
    for (name, interval) in [
        ("Clarinet in Ab", "m7"),
        ("Clarinet in Bb", "M-2"),
        ("Clarinet in Eb", "m3"),
        ("Horn in C", "P-8"),
        ("Horn in D", "m-7"),
        ("Horn in E", "m-6"),
        ("Horn in Eb or F", "M-6"),
        ("Horn in G", "P-4"),
        ("Trumpet in D", "M2"),
        ("Trumpet in F", "P4"),
        ("Clarinet in C or A", "m-3"),
        ("Trumpet in C", "P1"),
        ("Klarinette in B.", "M-2"),
    ] {
        let instrument = Instrument::from_name(name).unwrap();
        assert_eq!(
            instrument.transposition().unwrap().directed_name(),
            interval,
            "{name}"
        );
    }
}

#[test]
fn normalized_aliases_are_searchable_and_fit_the_longest_phrase() {
    assert!(tables::ALIASES.windows(2).all(|pair| pair[0].0 < pair[1].0));
    for &(name, class) in &tables::ALIASES {
        assert!(name.split_whitespace().count() <= tables::MAX_ALIAS_WORDS);
        assert!(kind_named(class).is_some(), "{class}");
        assert!(Instrument::from_name(name).is_ok(), "{name}");
    }
}
