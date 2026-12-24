use super::*;

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_guitar_tab() {
    check_export(
        "guitar-tab",
        r#"\version "2.26.0"
\include "predefined-guitar-fretboards.ly"
\storePredefinedDiagram #default-fret-table \chordmode { f/a } #guitar-tuning "x;o;3;2;1;1;"
harmony = \chordmode { f1/a b1:m }
\score { <<
  \new ChordNames \harmony
  \new FretBoards \harmony
  \new TabStaff <<
    \new TabVoice { \voiceOne <a' c''>2\arpeggio e'4\2 e'4\1 | r1 }
    \new TabVoice { \voiceTwo a,1\5 | r1 }
  >>
>> }"#,
        |_, measures| {
            let attributes = named(measures[0], "attributes")[0];
            assert_eq!(value(named(attributes, "clef")[0], "sign"), "TAB");
            let details = named(attributes, "staff-details")[0];
            assert_eq!(value(details, "staff-lines"), "6");
            let tuning = named(details, "staff-tuning");
            assert_eq!(value(tuning[0], "tuning-step"), "E");
            assert_eq!(value(tuning[0], "tuning-octave"), "2");
            assert_eq!(value(tuning[5], "tuning-octave"), "4");
            let notes = named(measures[0], "note");
            let frets = notes
                .iter()
                .map(|&note| {
                    let technical = named(named(note, "notations")[0], "technical")[0];
                    (value(technical, "string"), value(technical, "fret"))
                })
                .collect::<Vec<_>>();
            assert_eq!(
                frets,
                [("2", "10"), ("1", "8"), ("2", "5"), ("1", "0"), ("5", "0")]
            );
            let harmony = named(measures[0], "harmony")[0];
            assert_eq!(value(named(harmony, "bass")[0], "bass-step"), "A");
            let frame = named(harmony, "frame")[0];
            assert_eq!(value(frame, "frame-strings"), "6");
            let frame_notes = named(frame, "frame-note");
            assert_eq!(frame_notes.len(), 5);
            assert!(frame_notes
                .iter()
                .any(|&n| value(n, "string") == "5" && value(n, "fret") == "0"));
            for note in &notes[..2] {
                assert_eq!(named(named(*note, "notations")[0], "arpeggiate").len(), 1);
            }
            let barre = named(named(measures[1], "harmony")[0], "frame")[0];
            assert_eq!(
                barre
                    .descendants()
                    .filter(|n| n.has_tag_name("barre"))
                    .count(),
                2
            );
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_retuned_tab_and_staff() {
    check_export(
        "retuned-tab-and-staff",
        r#"\version "2.26.0"
\new GrandStaff <<
  \new Staff { e,1 | d,1 }
  \new TabStaff {
    e,1\6 |
    \set TabStaff.stringTunings = #guitar-drop-d-tuning
    d,1\6
  }
>>"#,
        |root, measures| {
            let parts = named(root, "part");
            assert_eq!(parts.len(), 1);
            assert_eq!(value(named(measures[0], "attributes")[0], "staves"), "2");
            for (index, measure) in measures.iter().enumerate() {
                let details = named(named(*measure, "attributes")[0], "staff-details")[0];
                assert_eq!(details.attribute("number"), Some("2"));
                let low_string = named(details, "staff-tuning")[0];
                assert_eq!(value(low_string, "tuning-step"), ["E", "D"][index]);
                let notes = named(*measure, "note");
                assert_eq!(value(notes[0], "staff"), "1");
                assert_eq!(value(notes[1], "staff"), "2");
                let technical = named(named(notes[1], "notations")[0], "technical")[0];
                assert_eq!(
                    (value(technical, "string"), value(technical, "fret")),
                    ("6", "0")
                );
            }
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_ukulele_tab() {
    check_export(
        "ukulele-tab",
        r#"\version "2.26.0"
\new TabStaff \with { stringTunings = #ukulele-tuning } { g'1\4 }"#,
        |_, measures| {
            let details = named(named(measures[0], "attributes")[0], "staff-details")[0];
            assert_eq!(value(details, "staff-lines"), "4");
            let tuning = named(details, "staff-tuning");
            assert_eq!(value(tuning[0], "tuning-step"), "G");
            assert_eq!(value(tuning[0], "tuning-octave"), "4");
            let note = named(measures[0], "note")[0];
            let technical = named(named(note, "notations")[0], "technical")[0];
            assert_eq!(
                (value(technical, "string"), value(technical, "fret")),
                ("4", "0")
            );
        },
    );
}
