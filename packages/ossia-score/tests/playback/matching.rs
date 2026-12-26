use crate::{build_index, build_layout, build_playback, parse_midi, SvgPage};
use ossia_types::ContentHash;

thread_local! {
    pub(super) static BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[test]
fn plain_notes_skip_the_head_index() {
    let index = build_index(r"\score { \new Staff { c'4 } }");
    let svg = r#"<svg viewBox="0 0 100 60">
      <g data-ossia-kind="NoteHead" data-ossia-id="c" data-ossia-staff="0"
         data-ossia-source="22:25" data-ossia-note="60,0,1,0,1" data-ossia-bounds="10 10 12 12"/>
    </svg>"#;
    let layout = build_layout(&index, &[SvgPage { page: 1, svg }]).unwrap();
    let midi = parse_midi(
        b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk\0\0\0\x0c\0\x90\x3c\x40\x60\x80\x3c\0\0\xff\x2f\0",
    )
    .unwrap();
    BUILDS.set(0);
    let playback = build_playback(&index, &layout, &midi, ContentHash::of(b"plain")).unwrap();
    assert_eq!(playback.notes.len(), 1);
    assert_eq!(BUILDS.get(), 0);
}

#[test]
fn drum_spelling_and_melodic_ornaments_share_one_head_index() {
    let source = r"\score { << \new Staff { d,4\mordent } \new DrumStaff \drummode { sna4 } >> }";
    let piano = source.find("d,4").unwrap();
    let drum = source.find("sna4").unwrap();
    let svg = format!(
        r#"<svg viewBox="0 0 100 60">
          <g data-ossia-kind="NoteHead" data-ossia-id="p" data-ossia-staff="0"
             data-ossia-source="{piano}:{}" data-ossia-note="38,0,1,0,1"
             data-ossia-ornament="-2,2" data-ossia-timing="0,1,1,4" data-ossia-bounds="10 10 12 12"/>
          <g data-ossia-kind="NoteHead" data-ossia-id="d" data-ossia-staff="1"
             data-ossia-source="{drum}:{}" data-ossia-note="38,0,1,0,1" data-ossia-unpitched="sna"
             data-ossia-ornament="-2,2" data-ossia-timing="0,1,1,4" data-ossia-bounds="10 30 12 32"/>
          <g data-ossia-kind="Script" data-ossia-id="m" data-ossia-owners="p"
             data-ossia-ornament="mordent" data-ossia-bounds="10 6 12 8"/>
          <g data-ossia-kind="Script" data-ossia-id="s" data-ossia-owners="d"
             data-ossia-ornament="mordent" data-ossia-bounds="10 26 12 28"/>
        </svg>"#,
        piano + 3,
        drum + 4
    );
    let midi = parse_midi(
        b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk\0\0\0\x14\
          \0\x90\x26\x40\0\x99\x26\x40\x60\x80\x26\0\0\x89\x26\0\0\xff\x2f\0",
    )
    .unwrap();
    let index = build_index(source);
    BUILDS.set(0);
    let empty = build_layout(&index, &[]).unwrap();
    build_playback(&index, &empty, &midi, ContentHash::of(b"midi")).unwrap();
    assert_eq!(BUILDS.get(), 0);

    let layout = build_layout(&index, &[SvgPage { page: 1, svg: &svg }]).unwrap();
    let playback = build_playback(&index, &layout, &midi, ContentHash::of(b"mixed")).unwrap();
    let (drums, piano): (Vec<_>, Vec<_>) = playback
        .notes
        .iter()
        .partition(|note| note.unpitched.is_some());
    assert_eq!(drums.len(), 1);
    assert_eq!(drums[0].unpitched.as_ref().unwrap().id, "sna");
    assert!(drums[0].ornament_anchor.is_none());
    assert_eq!(
        piano.iter().map(|n| n.pitch).collect::<Vec<_>>(),
        [38, 36, 38]
    );
    assert_eq!(BUILDS.get(), 1);
}

#[test]
fn a_shared_anchor_requires_matching_piano_pitches_and_a_unique_attack() {
    use ossia_types::{PlaybackNote, SampleInstrument};

    let attack = |pitch, instrument, part: &str| {
        (
            PlaybackNote {
                expression: None,
                piano_delay_seconds: None,
                piano_balance_gain: None,
                piano_sustain_seconds: None,
                part_id: part.into(),
                pitch,
                instrument,
                start_seconds: 0.,
                duration_seconds: 1.,
                velocity: Some(90),
                tremolo: None,
                unpitched: None,
                ornament_anchor: None,
            },
            0,
            1,
            0,
        )
    };
    let piano = SampleInstrument::Piano;
    let printed = [60, 64, 67].into_iter().collect();
    let resolve = |second| {
        super::chord_attack(
            [(0, 3), (1, 4)].into_iter(),
            &[attack(60, piano, "a"), second],
            &printed,
            60,
        )
    };
    assert_eq!(resolve(attack(64, piano, "a")), Some((0, 3)));
    assert_eq!(resolve(attack(64, piano, "b")), None);
    assert_eq!(resolve(attack(64, SampleInstrument::Clarinet, "a")), None);
    assert_eq!(resolve(attack(60, piano, "a")), None);
    assert_eq!(resolve(attack(63, piano, "a")), None);
}
