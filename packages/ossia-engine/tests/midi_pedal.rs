use super::*;

const MIDI: &[u8] = &[
    b'M', b'T', b'h', b'd', 0, 0, 0, 6, 0, 0, 0, 1, 1, 0xe0, b'M', b'T', b'r', b'k', 0, 0, 0, 22,
    0, 0x90, 60, 100, 0x83, 0x60, 0xb0, 64, 127, 0x83, 0x60, 0xb0, 64, 0, 0, 0x80, 60, 0, 0, 0xff,
    0x2f, 0,
];
const SOURCE: &str = "\\score {\n  <<\n    \\context Staff=trackA \\trackA\n  >>\n}";

#[test]
fn sustain_is_placed_on_the_matching_staff_at_midi_ticks() {
    let (result, losses) = preserve(MIDI, SOURCE).unwrap();
    assert!(losses.is_empty());
    assert!(
        result.contains("s4*480/480 <>\\sustainOn s4*480/480 <>\\sustainOff"),
        "{result}"
    );
}

#[test]
fn partial_pedal_and_unmapped_staff_are_reported() {
    let mut midi = MIDI.to_vec();
    let value = midi.windows(3).position(|w| w == [0xb0, 64, 127]).unwrap() + 2;
    midi[value] = 90;
    let (text, losses) = preserve(&midi, SOURCE).unwrap();
    assert!(text.contains("\\sustainOn"));
    assert_eq!(losses, [PARTIAL]);
    let (text, losses) = preserve(&midi, "\\score { { c'1 } }").unwrap();
    assert!(!text.contains("\\sustainOn"));
    assert!(losses.contains(&UNREPRESENTED.to_owned()));
}

#[test]
fn sequential_midi_cannot_share_a_pedal_timeline() {
    let mut midi = MIDI.to_vec();
    midi[9] = 2;
    let (text, losses) = preserve(&midi, SOURCE).unwrap();
    assert_eq!(text, SOURCE);
    assert_eq!(losses, [UNREPRESENTED]);
}

#[test]
fn multiple_note_channels_on_one_staff_are_reported() {
    let mut midi = MIDI.to_vec();
    midi[21] += 8;
    midi.splice(22..22, [0, 0x91, 62, 64, 0, 0x81, 62, 0]);
    let (text, losses) = preserve(&midi, SOURCE).unwrap();
    assert_eq!(text, SOURCE);
    assert_eq!(losses, [UNREPRESENTED]);
}
