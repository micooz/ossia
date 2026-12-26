use crate::{
    build_index, build_layout, build_playback, MidiDivision, MidiFile, MidiNote, MidiTrack, SvgPage,
};
use ossia_types::ContentHash;

fn play(upper: &str, lower: &str, velocities: [u8; 6]) -> Vec<u8> {
    let source = format!(
        r#"\score {{ \new PianoStaff << \new Staff {{ {upper} }} \new Staff {{ {lower} }} >> }}"#
    );
    let index = build_index(&source);
    let mut svg = String::from(r#"<svg viewBox="0 0 100 60">"#);
    let mut tracks = vec![];
    for (track, names) in [["c'4", "d'4", "e'4"], ["c4", "d4", "e4"]]
        .into_iter()
        .enumerate()
    {
        let mut notes = vec![];
        for (i, name) in names.into_iter().enumerate() {
            let start = source.find(name).unwrap();
            let end = start + name.len();
            let pitch = [60, 62, 64][i] - track as u8 * 12;
            let x = 10 + i * 20;
            let y = 10 + track * 20;
            svg.push_str(&format!(r#"<g data-ossia-kind="NoteHead" data-ossia-id="n{pitch}" data-ossia-staff="{track}" data-ossia-source="{start}:{end}" data-ossia-note="{pitch},{i},4,0,1" data-ossia-timing="{i},4,1,4,0" data-ossia-bounds="{x} {y} {} {}"/>"#,x+2,y+2));
            notes.push(MidiNote {
                velocity: velocities[track * 3 + i],
                note: pitch,
                time: i as u64 * 96,
                channel: track as u8,
                duration: Some(96),
                duration_reason: None,
            });
        }
        tracks.push(MidiTrack {
            track,
            name: None,
            programs: vec![],
            notes,
        });
    }
    svg.push_str(r#"<g data-ossia-kind="DynamicText" data-ossia-staff="0" data-ossia-bounds="10 16 12 18"/></svg>"#);
    let layout = build_layout(&index, &[SvgPage { page: 1, svg: &svg }]).unwrap();
    let midi = MidiFile {
        tracks,
        division: MidiDivision::Ppqn {
            ticks_per_quarter: 96,
        },
        format: 1,
        end_tick: 288,
        sustain: vec![],
        tempos: vec![],
        time_signatures: vec![],
    };
    let score = build_playback(&index, &layout, &midi, ContentHash::of(b"piano")).unwrap();
    score
        .notes
        .iter()
        .map(|note| note.velocity.unwrap())
        .collect()
}

#[test]
fn only_share_after_a_written_dynamic_and_follow_changes() {
    assert_eq!(
        play(r"c'4 d'4\pp e'4\mf", "c4 d4 e4", [90, 62, 86, 90, 90, 90]),
        [90, 90, 62, 62, 86, 86]
    );
}

#[test]
fn follow_hairpins_from_either_staff() {
    assert_eq!(
        play("c'4 d'4 e'4", r"c4\p\< d4 e4\f", [90, 90, 90, 69, 82, 95]),
        [69, 69, 82, 82, 95, 95]
    );
}

#[test]
fn protect_independent_marks_and_performed_velocities() {
    assert_eq!(
        play(r"c'4\p d'4 e'4", r"c4 d4\mf e4", [69, 69, 69, 90, 86, 86]),
        [90, 69, 86, 69, 86, 69]
    );
    assert_eq!(
        play(r"c'4\p d'4 e'4", "c4 d4 e4", [69, 69, 69, 90, 78, 90]),
        [90, 69, 78, 69, 90, 69]
    );
    assert_eq!(
        play("c'4 d'4 e'4", "c4 d4 e4", [69, 69, 69, 90, 90, 90]),
        [90, 69, 90, 69, 90, 69]
    );
}

#[test]
fn preserve_articulations_only_when_confirmed_by_sheet() {
    assert_eq!(
        play(r"c'4\p d'4 e'4", r"c4-. d4-. e4", [69, 69, 69, 94, 94, 90]),
        [73, 69, 73, 69, 69, 69]
    );
    assert_eq!(
        play(r"c'4\p d'4 e'4", "c4 d4 e4", [69, 69, 69, 94, 94, 90]),
        [94, 69, 94, 69, 90, 69]
    );
}

#[test]
fn do_not_spread_accented_or_custom_levels() {
    for upper in [r"c'4\sfz d'4 e'4", r"c'4\p d'4 e'4", r"c'4\p-> d'4 e'4"] {
        assert_eq!(
            play(upper, "c4 d4 e4", [120, 69, 69, 90, 90, 90]),
            [90, 120, 90, 69, 90, 69]
        );
    }
}

#[test]
fn italic_directions_shape_steady_attacks_only_on_their_own_staff() {
    for (direction, target, mid) in [("dim.", 69, 77), ("cresc.", 95, 91)] {
        let upper = format!(
            r#"c'4_\markup\italic "{direction}" d'4 e'4\{}"#,
            if target == 69 { "p" } else { "f" }
        );
        assert_eq!(
            play(&upper, r"c4\mf d4 e4", [86, 86, target, 86, 86, 86]),
            [86, 86, 86, mid, 86, target]
        );
        assert_eq!(
            play(&upper, r"c4\mf d4 e4", [86, 82, target, 86, 86, 86]),
            [86, 86, 86, 82, 86, target]
        );
    }
}

#[test]
fn text_does_not_add_a_second_ramp_to_an_explicit_hairpin() {
    for upper in [
        r#"c'4_\markup\italic "cresc."\< d'4 e'4\!"#,
        r#"c'4\<_\markup { \italic "dim." } d'4 e'4\!"#,
        r#"c'4^\markup { \italic "dim." "the lights" } d'4 e'4"#,
    ] {
        assert_eq!(play(upper, "c4 d4 e4", [90; 6]), [90; 6]);
    }
}
