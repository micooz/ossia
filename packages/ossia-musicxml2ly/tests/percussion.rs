use super::*;

#[test]
fn a_display_pitch_keeps_its_staff_position_without_an_accidental() {
    let stroke = Unpitched::from_display_name("F#4").unwrap();
    assert_eq!(stroke.display_name(), "F4");
}

#[test]
fn mixed_percussion_chords_keep_member_order() {
    let chord = PercussionChord::new(vec![
        Unpitched::displayed_at('G', 5).unwrap().into(),
        Note::from_name("D3").unwrap().into(),
        Unpitched::displayed_at('B', 4).unwrap().into(),
    ]);
    let pitches: Vec<_> = chord
        .written()
        .notes()
        .iter()
        .map(|note| note.pitch().name_with_octave())
        .collect();
    assert_eq!(pitches, ["G5", "D3", "B4"]);
}
