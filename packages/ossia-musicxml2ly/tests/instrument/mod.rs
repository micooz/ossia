use super::*;

impl Instrument {
    pub(crate) fn kind(&self) -> &str {
        &self.kind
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
