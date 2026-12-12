use super::*;
use crate::chord::Chord;
use crate::notation::Lyric;
use crate::{duration::DurationType, pitch::Pitch, rest::Rest};

#[test]
fn splitting_a_chord_preserves_incoming_and_outgoing_ties_per_pitch() {
    use TieType::{Continue, Start, Stop};

    let mut chord = Chord::new(
        "C4 E4 G4 B4"
            .split_whitespace()
            .map(|name| Note::from_name(name).unwrap())
            .collect(),
    );
    chord.set_duration(Duration::from_type(DurationType::Half));
    for (note, tie) in
        chord
            .notes_mut()
            .iter_mut()
            .zip([None, Some(Start), Some(Stop), Some(Continue)])
    {
        note.set_tie(tie.map(Tie::new));
    }

    let (StreamElement::Chord(first), StreamElement::Chord(second)) =
        split_element(&chord.into(), 1.5).unwrap()
    else {
        panic!("expected two chords");
    };
    let ties = |chord: &Chord| {
        chord
            .notes()
            .iter()
            .map(|note| note.tie().unwrap().tie_type())
            .collect::<Vec<_>>()
    };
    assert_eq!(ties(&first), [Start, Start, Continue, Continue]);
    assert_eq!(ties(&second), [Stop, Continue, Stop, Continue]);
    assert_eq!(first.duration().unwrap().quarter_length(), 1.5);
    assert_eq!(second.duration().unwrap().quarter_length(), 0.5);
}

#[test]
fn splitting_a_note_keeps_lyrics_and_visible_accidental_on_the_attack() {
    let mut pitch = Pitch::from_name("F#4").unwrap();
    pitch
        .written_accidental_mut()
        .unwrap()
        .set_display_status(Some(true));
    let mut note = Note::from_pitch(pitch).with_duration(Duration::from_type(DurationType::Half));
    note.lyrics_mut().push(Lyric::new("la"));

    let (StreamElement::Note(first), StreamElement::Note(second)) =
        split_element(&note.into(), 1.0).unwrap()
    else {
        panic!("expected two notes");
    };
    assert_eq!(first.lyrics()[0].text(), "la");
    assert!(second.lyrics().is_empty());
    assert_eq!(
        first.pitch().written_accidental().unwrap().display_status(),
        Some(true)
    );
    assert_eq!(
        second
            .pitch()
            .written_accidental()
            .unwrap()
            .display_status(),
        Some(false)
    );
    assert_eq!(second.pitch().ps(), 66.0);
}

#[test]
fn splitting_a_rest_preserves_silence_without_ties() {
    let rest = Rest::new(Duration::new(1.25).unwrap());
    let (StreamElement::Rest(first), StreamElement::Rest(second)) =
        split_element(&rest.into(), 1.0).unwrap()
    else {
        panic!("expected two rests");
    };
    assert!(first.tie().is_none());
    assert!(second.tie().is_none());
    assert_eq!(first.duration().quarter_length(), 1.0);
    assert_eq!(second.duration().quarter_length(), 0.25);
}

#[test]
fn complex_written_values_split_into_one_tie_chain_without_changing_the_total() {
    let mut duration = Duration::quarter();
    duration.add_duration_tuple(DurationType::Half, 0);
    duration.add_duration_tuple(DurationType::Eighth, 0);
    let note = Note::from_name("D4")
        .unwrap()
        .with_duration(duration.clone());
    let pieces = element_at_durations(&note.into(), &duration).unwrap();
    assert_eq!(pieces.len(), 3);
    let mut total = 0.0;
    for ((length, element), (expected, tie)) in pieces.iter().zip([
        (1.0, TieType::Start),
        (2.0, TieType::Continue),
        (0.5, TieType::Stop),
    ]) {
        let StreamElement::Note(note) = element else {
            panic!("expected note")
        };
        assert_eq!(*length, expected);
        assert_eq!(note.duration().unwrap().quarter_length(), expected);
        assert_eq!(note.tie().unwrap().tie_type(), tie);
        total += length;
    }
    assert_eq!(total, duration.quarter_length());
}

#[test]
fn splitting_a_note_keeps_spiccato_on_the_attack_and_staccato_on_the_release() {
    use crate::articulations::ArticulationKind::*;
    let mut note = Note::from_name("C4")
        .unwrap()
        .with_duration(Duration::from_type(DurationType::Half));
    note.articulations_mut().extend(
        [
            Spiccato,
            Staccato,
            StrongAccent,
            Staccatissimo,
            BreathMark,
            Tenuto,
            Doit,
            Falloff,
            Stress,
            DetachedLegato,
        ]
        .map(crate::articulations::Articulation::of_kind),
    );
    let (StreamElement::Note(first), StreamElement::Note(last)) =
        split_element(&note.into(), 1.0).unwrap()
    else {
        panic!("expected two notes")
    };
    let kinds = |note: &Note| {
        note.articulations()
            .iter()
            .map(|mark| mark.kind())
            .collect::<Vec<_>>()
    };
    assert_eq!(kinds(&first), [Spiccato, StrongAccent]);
    assert_eq!(
        kinds(&last),
        [
            Staccato,
            Staccatissimo,
            BreathMark,
            Tenuto,
            Doit,
            Falloff,
            Stress,
            DetachedLegato
        ]
    );
}
