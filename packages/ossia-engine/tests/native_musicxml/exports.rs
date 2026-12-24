use super::*;

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_ensemble() {
    check_export(
        "ensemble",
        r#"\version "2.26.0"
\score { \new StaffGroup <<
  \new Staff \with { instrumentName = "Clarinet" } {
    \transposition bes \time 6/8 \tempo 4. = 56 fis'8\p\< g' a' b' c'' cis''\f |
    \time 2/4 \tempo "Andante" d''4( e'') |
  }
  \new Staff \with { instrumentName = "Bass" } {
    \clef bass r8 d8 g a r4 | d2 |
  }
>> }"#,
        |root, measures| {
            let parts = named(root, "part");
            assert_eq!(parts.len(), 2);
            let attrs = named(measures[0], "attributes")[0];
            assert_eq!(value(named(attrs, "transpose")[0], "chromatic"), "-2");
            assert_eq!(value(named(attrs, "time")[0], "beats"), "6");
            assert_eq!(
                value(
                    named(named(measures[1], "attributes")[0], "time")[0],
                    "beats"
                ),
                "2"
            );
            let notes = named(measures[0], "note");
            assert_eq!(value(named(notes[0], "pitch")[0], "step"), "F");
            assert_eq!(value(named(notes[0], "pitch")[0], "alter"), "1");
            assert_eq!(value(named(notes[4], "pitch")[0], "step"), "C");
            assert_eq!(value(named(notes[5], "pitch")[0], "alter"), "1");
            let markers = measures[0]
                .descendants()
                .filter(|node| node.has_tag_name("wedge"))
                .map(|node| node.attribute("type").unwrap())
                .collect::<Vec<_>>();
            assert_eq!(markers, ["crescendo", "stop"]);
            let tempo = measures[0]
                .descendants()
                .find(|node| node.has_tag_name("sound"))
                .unwrap();
            assert_eq!(tempo.attribute("tempo"), Some("84"));
            let metronome = measures[0]
                .descendants()
                .find(|n| n.has_tag_name("metronome"))
                .unwrap();
            assert_eq!(value(metronome, "beat-unit"), "quarter");
            assert_eq!(named(metronome, "beat-unit-dot").len(), 1);
            assert_eq!(value(metronome, "per-minute"), "56");
            assert!(measures[1]
                .descendants()
                .any(|n| n.has_tag_name("words") && n.text() == Some("Andante")));
            let bass_measures = named(parts[1], "measure");
            assert_eq!(named(named(bass_measures[0], "note")[0], "rest").len(), 1);
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_cross_staff() {
    check_export(
        "cross-staff",
        r#"\version "2.26.0"
\score { \new PianoStaff <<
  \new Staff = "upper" \new Voice {
    \time 2/4
    c'16[ \change Staff = "lower" d'32\p e'32 f'16
          \change Staff = "upper" g'16] a'4 |
    a'4~ \change Staff = "lower" a'4 |
  }
  \new Staff = "lower" { \clef bass c2 | g2 | }
>> }"#,
        |root, measures| {
            let parts = named(root, "part");
            assert_eq!(parts.len(), 1);
            assert_eq!(value(named(measures[0], "attributes")[0], "staves"), "2");
            let notes = named(measures[0], "note");
            assert_eq!(
                notes.iter().map(|n| value(*n, "voice")).collect::<Vec<_>>(),
                ["1", "1", "1", "1", "1", "1", "2"]
            );
            assert_eq!(
                notes.iter().map(|n| value(*n, "staff")).collect::<Vec<_>>(),
                ["1", "2", "2", "2", "1", "1", "2"]
            );
            let primary_beam = notes
                .iter()
                .filter_map(|n| {
                    named(*n, "beam")
                        .into_iter()
                        .find(|beam| beam.attribute("number") == Some("1"))
                        .and_then(|beam| beam.text())
                })
                .collect::<Vec<_>>();
            assert_eq!(
                primary_beam,
                ["begin", "continue", "continue", "continue", "end"]
            );
            let third_beam = |note| {
                named(note, "beam")
                    .into_iter()
                    .find(|beam| beam.attribute("number") == Some("3"))
                    .and_then(|beam| beam.text())
            };
            assert_eq!(third_beam(notes[1]), Some("begin"));
            assert_eq!(third_beam(notes[2]), Some("end"));
            let direction = named(measures[0], "direction")[0];
            assert_eq!(value(direction, "voice"), "1");
            assert_eq!(value(direction, "staff"), "2");
            let tied = named(measures[1], "note");
            assert_eq!(value(tied[0], "staff"), "1");
            assert_eq!(value(tied[1], "staff"), "2");
            assert_eq!(named(tied[0], "tie")[0].attribute("type"), Some("start"));
            assert_eq!(named(tied[1], "tie")[0].attribute("type"), Some("stop"));
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_same_staff_voices() {
    check_export(
        "same-staff-voices",
        include_str!("../../../../tests/fixtures/musicxml/bach-sheep-voices.ly"),
        |_, measures| {
            assert_eq!(named(measures[0], "backup").len(), 1);
            assert!(named(measures[0], "note")
                .iter()
                .any(|note| value(*note, "voice") == "2"));
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_polyphonic_pickup() {
    check_export(
        "polyphonic-pickup",
        include_str!("../../../../tests/fixtures/musicxml/violin-pickup.ly"),
        |_, _| {},
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_piano_harmony() {
    check_export(
        "piano-harmony",
        include_str!("../../../../tests/fixtures/musicxml/majo-chord-names.ly"),
        |root, measures| {
            let parts = named(root, "part");
            assert_eq!(value(named(measures[0], "attributes")[0], "staves"), "2");
            assert!(!named(measures[0], "backup").is_empty());
            assert!(named(measures[0], "note")
                .iter()
                .any(|note| value(*note, "staff") == "2"));
            assert_eq!(parts.len(), 1);
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_selective_chord_tie() {
    check_export(
        "selective-chord-tie",
        r#"\version "2.26.0"
\new Staff { << { e'2~ e'2 } { a'2 a'2 } >> }"#,
        |_, measures| {
            let notes = named(measures[0], "note");
            assert_eq!(notes.len(), 4);
            for note in notes {
                let step = value(named(note, "pitch")[0], "step");
                assert_eq!(named(note, "tie").len(), usize::from(step == "E"));
            }
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_absolute() {
    check_export(
        "absolute",
        include_str!("../../../../tests/fixtures/musicxml/absolute.ly"),
        |_, _| {},
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_compressed_rest() {
    check_export(
        "compressed-rest",
        include_str!("../../../../tests/fixtures/musicxml/compressed-rest.ly"),
        |_, _| {},
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_split_score() {
    check_export(
        "split-score",
        "\\version \"2.26.0\"\n\\score { { c'1 } \\layout {} } \\score { { d'1 } \\midi {} }",
        |_, measures| {
            let note = named(measures[0], "note")[0];
            assert_eq!(value(named(note, "pitch")[0], "step"), "C");
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_lead_sheet() {
    check_export("lead-sheet", LEAD_SHEET, |root, measures| {
        assert_eq!(value(named(root, "work")[0], "work-title"), "月亮 & 山");
        assert_eq!(measures[0].attribute("number"), Some("0"));
        assert_eq!(measures[0].attribute("implicit"), Some("yes"));
        let attrs = named(measures[0], "attributes")[0];
        assert_eq!(value(attrs, "divisions"), "3");
        assert_eq!(value(named(attrs, "key")[0], "fifths"), "-1");
        assert_eq!(value(named(attrs, "key")[0], "mode"), "minor");
        let harmony = named(measures[1], "harmony")[0];
        assert_eq!(value(named(harmony, "root")[0], "root-step"), "D");
        assert_eq!(value(named(harmony, "bass")[0], "bass-step"), "F");
        assert_eq!(value(harmony, "kind"), "minor");
        let notes = named(measures[1], "note");
        assert_eq!(value(notes[0], "duration"), "1");
        assert_eq!(
            value(named(notes[0], "time-modification")[0], "actual-notes"),
            "3"
        );
        assert_eq!(value(named(notes[0], "lyric")[0], "text"), "好");
        assert_eq!(value(named(notes[0], "lyric")[1], "text"), "看");
        assert_eq!(
            named(named(notes[2], "lyric")[0], "extend")[0].attribute("type"),
            Some("stop")
        );
        assert_eq!(named(notes[4], "chord").len(), 1);
        assert_eq!(named(notes[3], "tie")[0].attribute("type"), Some("start"));
        assert_eq!(named(notes[5], "tie")[0].attribute("type"), Some("stop"));
        assert_eq!(
            named(measures[2], "barline")[0]
                .descendants()
                .find(|n| n.has_tag_name("ending"))
                .unwrap()
                .attribute("number"),
            Some("1")
        );
        assert_eq!(
            named(measures[3], "barline")[0]
                .descendants()
                .find(|n| n.has_tag_name("ending"))
                .unwrap()
                .attribute("number"),
            Some("2")
        );
    });
}
