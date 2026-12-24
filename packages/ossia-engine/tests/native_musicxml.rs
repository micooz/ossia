use ossia_engine::{DocumentId, Engine, ErrorCode, InputFormat, RunContext, SourceSnapshot};
use roxmltree::{Document, Node};
use std::{path::PathBuf, time::Duration};

#[path = "native_musicxml/checks.rs"]
mod checks;
use checks::{named, validate_measure_timing, validate_schema, value};

#[path = "native_musicxml/drums.rs"]
mod drums;

#[path = "native_musicxml/community.rs"]
mod community;

const LEAD_SHEET: &str = include_str!("../../../tests/fixtures/musicxml/chinese-lead-sheet.ly");

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn native_musicxml_import_renders_orphan_slashed_grace() {
    use ossia_engine::{CompileOptions, RenderFormat};
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let mut run = RunContext::default();
    run.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let report = engine
        .convert(
            include_bytes!("../../../tests/fixtures/musicxml/orphan-slashed-grace.musicxml"),
            InputFormat::MusicXml,
            None,
            &run,
        )
        .unwrap();
    let source = report.source.unwrap();
    assert!(source.contains("\\slashedGrace { d8 }"), "{source}");
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.into_bytes()).unwrap();
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                point_and_click: true,
            },
            &work.path().join("assets"),
            &run,
        )
        .unwrap();
    assert!(
        render.format_errors.is_empty(),
        "{:?}",
        render.format_errors
    );
    assert!(!render.pages.is_empty());
    assert!(render.midi.is_some());
}

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn native_musicxml_import_keeps_inline_clef_and_tied_note() {
    use ossia_engine::{CompileOptions, RenderFormat};
    use ossia_score::{parse_midi, MidiDivision};

    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let mut run = RunContext::default();
    run.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let report = engine
        .convert(
            include_bytes!("../../../tests/fixtures/musicxml/inline-clef.musicxml"),
            InputFormat::MusicXml,
            None,
            &run,
        )
        .unwrap();
    let source = report.source.unwrap();
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let assets = work.path().join("assets");
    let rendered = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Midi],
                point_and_click: false,
            },
            &assets,
            &run,
        )
        .unwrap();
    let midi =
        parse_midi(&std::fs::read(assets.join(rendered.midi.unwrap().path)).unwrap()).unwrap();
    let MidiDivision::Ppqn { ticks_per_quarter } = midi.division else {
        panic!("expected MIDI ticks per quarter");
    };
    let mut notes: Vec<_> = midi
        .tracks
        .iter()
        .flat_map(|track| &track.notes)
        .map(|note| (note.note, note.time, note.duration.unwrap()))
        .collect();
    notes.sort_unstable();
    let beat = u64::from(ticks_per_quarter);
    assert_eq!(notes, [(55, 4 * beat, 4 * beat), (72, 0, 8 * beat)]);

    let roundtrip = export(&engine, &source, &run);
    let doc = Document::parse(std::str::from_utf8(&roundtrip).unwrap()).unwrap();
    let part = named(doc.root_element(), "part")[0];
    let bars = named(part, "measure");
    let divisions = value(named(bars[0], "attributes")[0], "divisions");
    let inline = named(bars[1], "attributes")
        .into_iter()
        .find(|&attrs| !named(attrs, "clef").is_empty())
        .expect("the imported upper staff must still change clef");
    let clef = named(inline, "clef")[0];
    assert_eq!(clef.attribute("number"), Some("1"));
    assert_eq!(value(clef, "sign"), "F");
    assert_eq!(value(clef, "line"), "4");
    let seek = inline.prev_sibling_element().unwrap();
    assert!(seek.has_tag_name("forward"));
    assert_eq!(value(seek, "duration"), divisions);
}

fn export(engine: &Engine, source: &str, run: &RunContext) -> Vec<u8> {
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    engine
        .export_musicxml(&snapshot, run)
        .unwrap_or_else(|error| panic!("{error:?}"))
}

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn native_musicxml_exports_multiple_chord_tracks() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::new(Duration::from_secs(120));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let source = r#"\version "2.26.0"
\score {
  \new StaffGroup <<
    \new ChordNames \chordmode { c2:maj9 g2:11 }
    \new ChordNames { \omit ChordName \chordmode { a2:m9/+b s2 } }
    \new PianoStaff << \new Staff { c'1 } \new Staff { c1 } >>
    \new StaffGroup <<
      \new ChordNames \chordmode { d1:m }
      \new Staff { d'1 }
    >>
  >>
}
"#;
    let xml = export(&engine, source, &run);
    validate_schema(&xml, work.path(), "multiple-chord-tracks");
    let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    let parts = named(doc.root_element(), "part");
    assert_eq!(parts.len(), 2);
    let harmonies = named(named(parts[0], "measure")[0], "harmony");
    assert_eq!(
        harmonies
            .iter()
            .map(|&chord| value(chord, "kind"))
            .collect::<Vec<_>>(),
        ["major-ninth", "minor-ninth", "dominant-11th"]
    );
    assert_eq!(harmonies[0].attribute("print-object"), None);
    assert_eq!(harmonies[1].attribute("print-object"), Some("no"));
    assert_eq!(value(named(harmonies[1], "bass")[0], "bass-step"), "B");
    let divisions = value(
        named(named(parts[0], "measure")[0], "attributes")[0],
        "divisions",
    )
    .parse::<i64>()
    .unwrap();
    assert!(named(harmonies[0], "offset").is_empty());
    assert!(named(harmonies[1], "offset").is_empty());
    assert_eq!(value(harmonies[2], "offset"), (divisions * 2).to_string());
    let harmonies = named(named(parts[1], "measure")[0], "harmony");
    assert_eq!(harmonies.len(), 1);
    assert_eq!(value(harmonies[0], "kind"), "minor");
    validate_measure_timing(doc.root_element(), "multiple-chord-tracks");
}

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn native_musicxml_exports_editable_notation() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let mut run = RunContext::new(Duration::from_secs(120));
    run.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    for (name, source) in [
        ("lead-sheet", LEAD_SHEET),
        (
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
        ),
        (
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
        ),
        (
            "same-staff-voices",
            include_str!("../../../tests/fixtures/musicxml/bach-sheep-voices.ly"),
        ),
        (
            "polyphonic-pickup",
            include_str!("../../../tests/fixtures/musicxml/violin-pickup.ly"),
        ),
        (
            "piano-harmony",
            include_str!("../../../tests/fixtures/musicxml/majo-chord-names.ly"),
        ),
        (
            "repeat",
            include_str!("../../../tests/fixtures/musicxml/repeat.ly"),
        ),
        (
            "doraemon-three-endings",
            include_str!("../../../tests/fixtures/musicxml/doraemon-original.ly"),
        ),
        (
            "shared-endings",
            r#"\version "2.26.0"
{
  \repeat volta 5 {
    c'1
    \alternative { \volta 1,2 { d'1 } \volta 3 { e'1 } \volta 4,5 { f'1 } }
  }
  \repeat volta 3 { g'1 }
}"#,
        ),
        (
            "implicit-final-pass",
            r#"\version "2.26.0"
{ \repeat volta 2 { c'1 } \alternative { \volta 1 { d'1 } } e'1 }"#,
        ),
        (
            "mid-measure-repeat",
            r#"\version "2.26.0"
{ \time 4/4
  \repeat volta 2 { \partial 4 c'4 | d'1 | e'2. }
  \repeat volta 2 { f'4 | g'1 | a'2. }
}"#,
        ),
        (
            "sor-original",
            include_str!("../../../tests/fixtures/musicxml/sor-original.ly"),
        ),
        (
            "selective-chord-tie",
            r#"\version "2.26.0"
\new Staff { << { e'2~ e'2 } { a'2 a'2 } >> }"#,
        ),
        (
            "absolute",
            include_str!("../../../tests/fixtures/musicxml/absolute.ly"),
        ),
        (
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
        ),
        (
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
        ),
        (
            "ukulele-tab",
            r#"\version "2.26.0"
\new TabStaff \with { stringTunings = #ukulele-tuning } { g'1\4 }"#,
        ),
        (
            "grace-notes",
            r#"\version "2.26.0"
{ \time 2/4
  \grace { <c' e'>16[ d'16] } e'4 \acciaccatura fis'16 g'4 |
  \appoggiatura a'8 b'2 |
}"#,
        ),
        (
            "goldberg-aria",
            include_str!("../../../tests/fixtures/musicxml/bach-goldberg-aria.ly"),
        ),
        (
            "grace-pickup-cross-staff",
            r#"\version "2.26.0"
\new PianoStaff <<
  \new Staff = "upper" \new Voice {
    \partial 4
    \grace { c'16[ \change Staff = "lower" d'] \change Staff = "upper" }
    e'4 | f'1 |
  }
  \new Staff = "lower" { \clef bass \acciaccatura d16 c4 | c1 | }
>>"#,
        ),
        (
            "grace-with-tie-and-tuplet",
            r#"\version "2.26.0"
{
  \tuplet 3/2 { c'8 d' e' } \grace { f'16~ } f'4
  \tuplet 3/2 { \grace { e'16 } d'8 e' f' } g'4 |
}"#,
        ),
        (
            "compressed-rest",
            include_str!("../../../tests/fixtures/musicxml/compressed-rest.ly"),
        ),
        (
            "split-score",
            "\\version \"2.26.0\"\n\\score { { c'1 } \\layout {} } \\score { { d'1 } \\midi {} }",
        ),
    ] {
        let bytes = export(&engine, source, &run);
        validate_schema(&bytes, work.path(), name);
        let doc = Document::parse(std::str::from_utf8(&bytes).unwrap()).unwrap();
        let root = doc.root_element();
        assert!(root.has_tag_name("score-partwise"));
        assert_eq!(root.attribute("version"), Some("4.0"));
        validate_measure_timing(root, name);
        let mut parts = named(root, "part");
        assert!(!parts.is_empty(), "{name}");
        let measures = named(parts.remove(0), "measure");
        assert!(!measures.is_empty(), "{name}");
        match name {
            "doraemon-three-endings" | "shared-endings" | "implicit-final-pass" => {
                let mut endings = Vec::new();
                let mut repeats = Vec::new();
                for measure in &measures {
                    let number = measure.attribute("number").unwrap();
                    for barline in named(*measure, "barline") {
                        let side = barline.attribute("location").unwrap();
                        for ending in named(barline, "ending") {
                            endings.push((
                                number,
                                side,
                                ending.attribute("number").unwrap(),
                                ending.attribute("type").unwrap(),
                            ));
                        }
                        for repeat in named(barline, "repeat") {
                            repeats.push((
                                number,
                                side,
                                repeat.attribute("direction").unwrap(),
                                repeat.attribute("times"),
                            ));
                        }
                    }
                }
                if name == "doraemon-three-endings" {
                    assert_eq!(measures.len(), 49);
                    assert_eq!(
                        endings,
                        [
                            ("27", "left", "1", "start"),
                            ("34", "right", "1", "stop"),
                            ("35", "left", "2", "start"),
                            ("42", "right", "2", "stop"),
                            ("43", "left", "3", "start"),
                            ("49", "right", "3", "discontinue"),
                        ]
                    );
                    assert_eq!(
                        repeats,
                        [
                            ("9", "left", "forward", None),
                            ("34", "right", "backward", None),
                            ("42", "right", "backward", None),
                        ]
                    );
                } else if name == "shared-endings" {
                    assert_eq!(
                        endings,
                        [
                            ("2", "left", "1,2", "start"),
                            ("2", "right", "1,2", "stop"),
                            ("3", "left", "3", "start"),
                            ("3", "right", "3", "stop"),
                            ("4", "left", "4,5", "start"),
                            ("4", "right", "4,5", "stop"),
                        ]
                    );
                    assert_eq!(
                        repeats,
                        [
                            ("1", "left", "forward", None),
                            ("2", "right", "backward", Some("3")),
                            ("3", "right", "backward", None),
                            ("4", "right", "backward", None),
                            ("5", "left", "forward", None),
                            ("5", "right", "backward", Some("3")),
                        ]
                    );
                } else {
                    assert_eq!(
                        endings,
                        [("2", "left", "1", "start"), ("2", "right", "1", "stop")]
                    );
                    assert_eq!(
                        repeats,
                        [
                            ("1", "left", "forward", None),
                            ("2", "right", "backward", None),
                        ]
                    );
                }
            }
            "mid-measure-repeat" => {
                let measure_lengths = measures
                    .iter()
                    .map(|&m| {
                        named(m, "note")
                            .iter()
                            .map(|&n| value(n, "duration").parse::<i64>().unwrap())
                            .sum::<i64>()
                    })
                    .collect::<Vec<_>>();
                let divisions = value(named(measures[0], "attributes")[0], "divisions")
                    .parse::<i64>()
                    .unwrap();
                assert_eq!(
                    measure_lengths
                        .iter()
                        .map(|l| l / divisions)
                        .collect::<Vec<_>>(),
                    [1, 4, 3, 1, 4, 3]
                );
                assert_eq!(measures[2].attribute("number"), Some("2"));
                assert_eq!(measures[3].attribute("number"), Some("2.1"));
                assert_eq!(measures[3].attribute("implicit"), Some("yes"));
                assert_eq!(measures[4].attribute("number"), Some("3"));
                for (at, direction) in [
                    (0, "forward"),
                    (2, "backward"),
                    (3, "forward"),
                    (5, "backward"),
                ] {
                    assert_eq!(
                        named(named(measures[at], "barline")[0], "repeat")[0]
                            .attribute("direction"),
                        Some(direction)
                    );
                }
            }
            "sor-original" => {
                assert_eq!(measures.len(), 26);
                assert_eq!(parts.len(), 1);
                for staff in [measures, named(parts[0], "measure")] {
                    assert_eq!(staff.len(), 26);
                    assert_eq!(staff[9].attribute("implicit"), Some("yes"));
                    let repeats = staff
                        .iter()
                        .flat_map(|&measure| {
                            named(measure, "barline")
                                .into_iter()
                                .flat_map(|barline| named(barline, "repeat"))
                                .map(move |r| {
                                    (
                                        measure.attribute("number"),
                                        r.attribute("direction"),
                                        r.attribute("times"),
                                    )
                                })
                        })
                        .collect::<Vec<_>>();
                    assert_eq!(
                        repeats,
                        [
                            (Some("0"), Some("forward"), None),
                            (Some("8"), Some("backward"), Some("2")),
                            (Some("8.1"), Some("forward"), None),
                            (Some("24"), Some("backward"), Some("2")),
                        ]
                    );
                    let tied = named(staff[19], "note")
                        .into_iter()
                        .flat_map(|note| {
                            named(note, "tie").into_iter().map(move |tie| {
                                (
                                    value(named(note, "pitch")[0], "step"),
                                    tie.attribute("type"),
                                )
                            })
                        })
                        .collect::<Vec<_>>();
                    assert_eq!(tied, [("E", Some("start")), ("E", Some("stop"))]);
                }
            }
            "selective-chord-tie" => {
                let notes = named(measures[0], "note");
                assert_eq!(notes.len(), 4);
                for note in notes {
                    let step = value(named(note, "pitch")[0], "step");
                    assert_eq!(named(note, "tie").len(), usize::from(step == "E"));
                }
            }
            "guitar-tab" => {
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
            }
            "retuned-tab-and-staff" => {
                assert!(parts.is_empty());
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
            }
            "ukulele-tab" => {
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
            }
            "grace-notes" => {
                let notes = named(measures[0], "note");
                assert_eq!(notes.len(), 6);
                for index in [0, 1, 2, 4] {
                    let note = notes[index];
                    assert_eq!(value(note, "type"), "16th");
                    assert!(named(note, "duration").is_empty());
                    let slash = if index == 4 { "yes" } else { "no" };
                    assert_eq!(named(note, "grace")[0].attribute("slash"), Some(slash));
                }
                assert_eq!(named(notes[1], "chord").len(), 1);
                assert_eq!(named(notes[0], "beam")[0].text(), Some("begin"));
                assert_eq!(named(notes[2], "beam")[0].text(), Some("end"));
                assert_eq!(value(notes[3], "duration"), value(notes[5], "duration"));
                let slur = |note: Node<'_, '_>| {
                    named(named(note, "notations")[0], "slur")[0]
                        .attribute("type")
                        .unwrap()
                        .to_owned()
                };
                assert_eq!(slur(notes[4]), "start");
                assert_eq!(slur(notes[5]), "stop");
                let appoggiatura = named(measures[1], "note")[0];
                assert_eq!(value(appoggiatura, "type"), "eighth");
                assert_eq!(
                    named(appoggiatura, "grace")[0].attribute("slash"),
                    Some("no")
                );
            }
            "goldberg-aria" => {
                assert_eq!(measures.len(), 32);
                let graces = root.descendants().filter(|node| node.has_tag_name("grace"));
                assert_eq!(graces.clone().count(), 27);
                assert!(graces
                    .into_iter()
                    .all(|g| g.attribute("slash") == Some("no")));
            }
            "grace-with-tie-and-tuplet" => {
                let notes = named(measures[0], "note");
                assert_eq!(named(notes[3], "tie")[0].attribute("type"), Some("start"));
                assert_eq!(named(notes[4], "tie")[0].attribute("type"), Some("stop"));
                assert!(named(notes[5], "time-modification").is_empty());
                assert_eq!(named(notes[6], "time-modification").len(), 1);
            }
            "grace-pickup-cross-staff" => {
                assert_eq!(measures[0].attribute("number"), Some("0"));
                assert_eq!(measures[0].attribute("implicit"), Some("yes"));
                let notes = named(measures[0], "note");
                assert_eq!(notes.len(), 5);
                assert_eq!(
                    notes.iter().map(|n| value(*n, "voice")).collect::<Vec<_>>(),
                    ["1", "1", "1", "2", "2"]
                );
                assert_eq!(
                    notes.iter().map(|n| value(*n, "staff")).collect::<Vec<_>>(),
                    ["1", "2", "1", "2", "2"]
                );
                assert_eq!(named(notes[0], "beam")[0].text(), Some("begin"));
                assert_eq!(named(notes[1], "beam")[0].text(), Some("end"));
                assert_eq!(named(notes[3], "grace")[0].attribute("slash"), Some("yes"));
            }
            "cross-staff" => {
                assert!(parts.is_empty());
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
            }
            "lead-sheet" => {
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
            }
            "piano-harmony" => {
                assert_eq!(value(named(measures[0], "attributes")[0], "staves"), "2");
                assert!(!named(measures[0], "backup").is_empty(), "{name}");
                assert!(named(measures[0], "note")
                    .iter()
                    .any(|note| value(*note, "staff") == "2"));
                assert!(parts.is_empty());
            }
            "ensemble" => {
                assert_eq!(parts.len(), 1);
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
                let bass_measures = named(parts[0], "measure");
                assert_eq!(named(named(bass_measures[0], "note")[0], "rest").len(), 1);
            }
            "same-staff-voices" => {
                assert_eq!(named(measures[0], "backup").len(), 1);
                assert!(named(measures[0], "note")
                    .iter()
                    .any(|note| value(*note, "voice") == "2"));
            }
            "split-score" => {
                let note = named(measures[0], "note")[0];
                assert_eq!(value(named(note, "pitch")[0], "step"), "C");
            }
            _ => {}
        }
    }

    let imported = engine
        .convert(
            include_bytes!("../../../tests/fixtures/musicxml/xml-clean.musicxml"),
            InputFormat::MusicXml,
            None,
            &run,
        )
        .unwrap();
    let source = imported.source.unwrap();
    assert!(source.contains("c1"));
    let mut source = source.replacen("c1", "es1", 1);
    source.push_str("\n\\header { title = \"Edited XML source\" }\n");
    let edited = export(&engine, &source, &run);
    let text = std::str::from_utf8(&edited).unwrap();
    let doc = Document::parse(text).unwrap();
    assert!(text.contains("Edited XML source"));
    let pitch = doc
        .descendants()
        .find(|node| node.has_tag_name("pitch"))
        .unwrap();
    assert_eq!(value(pitch, "step"), "E");
    assert_eq!(value(pitch, "alter"), "-1");
    validate_schema(&edited, work.path(), "edited-import");
}

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn native_musicxml_refuses_unsupported_notation_and_respects_context() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    for (source, feature) in [
        (
            r#"\new Staff << { c'2 \repeat volta 2 { d'2 } e'1 } \\ { g1 a1 } >>"#,
            "repeat boundary",
        ),
        (
            r#"{ \set tieWaitForNote = ##t c'4~ d'4 c'2 }"#,
            "non-adjacent tie",
        ),
        (r#"{ c'4\=1( d'\=2( e'\=1) f' }"#, "unclosed slur"),
        (r#"{ c'4) d'2. }"#, "unmatched slur"),
        (
            r#"{ \tuplet 3/2 { c'8*5 d'8 e'8 } }"#,
            "scaled duration inside a tuplet",
        ),
        ("\\score {{ c'1 }} \\score {{ d'1 }}", "one unambiguous"),
        (r#"\new DrumStaff \drummode { tri1 }"#, "triangle"),
        (
            r#"\new DrumStaff \with { \override StaffSymbol.line-count = #0 } \drummode { bd1 }"#,
            "drum staff line count",
        ),
        (
            r#"\new DrumStaff \drummode { \clef bass bd1 }"#,
            "nonstandard drum clef",
        ),
        (r#"\new Staff { \clef percussion c'1 }"#, "percussion clef"),
        (
            r#"\new DrumStaff \with { drumStyleTable = #timbales-style } \drummode { bd1 }"#,
            "drum style",
        ),
        (
            r#"{ \repeat volta 2 { \repeat volta 2 { c'1 } } }"#,
            "nested volta",
        ),
        (
            r#"{ \repeat volta 3 { c'1 } \alternative { \volta 1,3 { d'1 } \volta 2 { e'1 } } }"#,
            "alternative endings that do not cover consecutive repeat passes",
        ),
        (
            r#"\new Staff << { \repeat volta 2 { c'2 } d'2 } \\ { g'1 } >>"#,
            "repeat boundary",
        ),
        (
            r#"\new StaffGroup <<
          \new Staff = "up" \new Voice { c'1 \change Staff = "down" d'1 }
          \new Staff = "down" { s1 s1 }
        >>"#,
            "cross-staff",
        ),
        ("{ \\repeat segno 2 { c'1 } }", "jump"),
        (r#"{ \grace { r16 c' } d'1 }"#, "grace rest"),
        (
            r#"\new TabStaff { c,,,1 }"#,
            "without a playable integer fret",
        ),
        (
            r#"\score { <<
              \new ChordNames \chordmode { c1 }
              \new FretBoards \chordmode { g1 }
              \new TabStaff { c'1 }
            >> }"#,
            "matching chord symbol",
        ),
    ] {
        let source = format!("\\version \"2.26.0\"\n{source}\n");
        let snapshot = SourceSnapshot::new(DocumentId::new(), source.into_bytes()).unwrap();
        let error = engine.export_musicxml(&snapshot, &run).unwrap_err();
        assert_eq!(
            error.code,
            ErrorCode::UnsupportedSource,
            "{source}: {error:?}",
            source = snapshot.source()
        );
        assert!(error.message.contains(feature), "{error:?}");
        if matches!(feature, "cross-staff" | "triangle" | "drum style") {
            assert!(
                error
                    .detail
                    .as_ref()
                    .and_then(|detail| detail.get("position"))
                    .is_some(),
                "{error:?}"
            );
        }
    }
    let snapshot = SourceSnapshot::new(DocumentId::new(), LEAD_SHEET.as_bytes().to_vec()).unwrap();
    let cancelled = RunContext::default();
    cancelled.cancellation.cancel();
    assert_eq!(
        engine
            .export_musicxml(&snapshot, &cancelled)
            .unwrap_err()
            .code,
        ErrorCode::Cancelled
    );
    let expired = RunContext::new(Duration::ZERO);
    assert_eq!(
        engine
            .export_musicxml(&snapshot, &expired)
            .unwrap_err()
            .detail
            .unwrap()["reason"],
        "timeout"
    );
}

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn native_musicxml_preserves_cross_bar_chords_and_scaled_rhythm() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let ly = r#"\version "2.26.0"
        \new Staff { \time 4/4 r2. <c' e'>2~ <c' e'>4 r1*5/2
            g'8*2/3 a'8*2/3 b'8*2/3 c''8*4 }"#;
    let xml = export(&engine, ly, &run);
    validate_schema(&xml, work.path(), "scaled");
    let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    let root = doc.root_element();
    validate_measure_timing(root, "scaled");
    let bars = named(named(root, "part")[0], "measure");
    assert_eq!(bars.len(), 5);
    let q = value(named(bars[0], "attributes")[0], "divisions")
        .parse::<i64>()
        .unwrap();
    let notes = named(bars[1], "note");
    for n in &notes[..2] {
        assert_eq!(value(*n, "duration"), q.to_string());
        let ties = named(*n, "tie");
        assert_eq!(ties.len(), 2);
        assert_eq!(ties[0].attribute("type"), Some("stop"));
        assert_eq!(ties[1].attribute("type"), Some("start"));
    }
    let last = named(bars[4], "note");
    for note in &last[..3] {
        assert_eq!(value(*note, "duration").parse::<i64>().unwrap() * 3, q);
        let ratio = named(*note, "time-modification")[0];
        assert_eq!(value(ratio, "actual-notes"), "3");
        assert_eq!(value(ratio, "normal-notes"), "2");
    }
    assert_eq!(value(last[3], "type"), "half");
}

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn native_musicxml_keeps_resolved_spans_and_unison_heads() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let ly = r#"\version "2.26.0"
        \new Staff { c'4\=1( d'4\=2( e'4\=1) <f' f'>4\=2) g'4 ~ g'4 a'2 }"#;
    let xml = export(&engine, ly, &run);
    let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    let elements = |name| doc.descendants().filter(|n| n.has_tag_name(name)).count();
    assert_eq!(elements("pitch"), 8);
    assert_eq!(elements("chord"), 1);
    for kind in ["tie", "tied"] {
        let endpoints: Vec<_> = doc
            .descendants()
            .filter(|n| n.has_tag_name(kind))
            .map(|n| n.attribute("type").unwrap())
            .collect();
        assert_eq!(endpoints, ["start", "stop"], "{kind}");
    }
    let slurs = doc
        .descendants()
        .filter(|n| n.has_tag_name("slur"))
        .map(|n| (n.attribute("type").unwrap(), n.attribute("number").unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        slurs,
        [("start", "1"), ("start", "2"), ("stop", "1"), ("stop", "2")]
    );
}

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn native_musicxml_roundtrips_plain_sustain_across_a_barline() {
    use ossia_engine::{CompileOptions, RenderFormat};
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let mut run = RunContext::default();
    run.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let source = r#"\version "2.26.0"
      \score { \new Staff << { \time 4/4 c'2. d'2 e'4 fis'2 }
        \\ { g'1 a'1 } >> \layout {} \midi {} }"#;
    let xml = export(&engine, source, &run);
    let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    let elements = |tag| doc.descendants().filter(|n| n.has_tag_name(tag)).count();
    assert_eq!(elements("measure"), 2);
    assert_eq!(elements("tie"), 2);
    let converted = engine
        .convert(&xml, InputFormat::MusicXml, None, &run)
        .unwrap()
        .source
        .unwrap();
    let pitches = |ly: &str, name: &str| {
        let snapshot = SourceSnapshot::new(DocumentId::new(), ly.as_bytes().to_vec()).unwrap();
        let out = work.path().join(name);
        let rendered = engine
            .compile(
                &snapshot,
                &CompileOptions {
                    formats: vec![RenderFormat::Midi],
                    point_and_click: false,
                },
                &out,
                &run,
            )
            .unwrap();
        let data = std::fs::read(out.join(rendered.midi.unwrap().path)).unwrap();
        let midi = ossia_score::parse_midi(&data).unwrap();
        let mut notes = midi
            .tracks
            .iter()
            .flat_map(|t| &t.notes)
            .map(|n| (n.note, n.time, n.duration))
            .collect::<Vec<_>>();
        notes.sort_unstable();
        notes
    };
    let original = pitches(source, "original");
    assert_eq!(original.len(), 6);
    assert_eq!(pitches(&converted, "roundtrip"), original);
}

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn native_inferred_piano_triplets_render_and_play_at_the_written_subdivisions() {
    use ossia_engine::{CompileOptions, RenderFormat};
    use ossia_midi2xml::{
        quantize_piano_performance, write_musicxml_with_pickup, NotationGrid, NotationInstrument,
        PerformanceNote, TimeSignature,
    };
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 1.0]).unwrap();
    let meter = [TimeSignature {
        tick: 0,
        numerator: 2,
        denominator: 4,
    }];
    let mut expected = vec![
        (45_u8, 0_u64, 960_u64),
        (76, 0, 160),
        (77, 480, 480),
        (64, 720, 240),
        (72, 840, 120),
    ];
    for (start, step, pitches) in [
        (0, 160, [60, 61, 62]),
        (480, 80, [61, 60, 59]),
        (720, 40, [60, 61, 62]),
        (960, 160, [72, 74, 76]),
        (1440, 160, [77, 76, 74]),
    ] {
        for (j, pitch) in pitches.into_iter().enumerate() {
            expected.push((pitch, start + j as u64 * step, step));
        }
    }
    let input: Vec<_> = expected
        .iter()
        .map(|&(pitch, tick, duration)| {
            // The second bar is played late with a gradually decreasing delay.
            let delay = if tick < 960 {
                0
            } else {
                40 - (tick - 960) / 40
            };
            PerformanceNote {
                pitch,
                velocity: 72,
                start_seconds: (tick + delay) as f64 / 480.0,
                end_seconds: (tick + delay + duration - 3) as f64 / 480.0,
            }
        })
        .collect();
    let (quantized, _) = quantize_piano_performance(&grid, &input, &[], None, &meter, 0).unwrap();
    let xml =
        write_musicxml_with_pickup(&quantized.notes, &meter, 0, NotationInstrument::Piano).unwrap();
    assert_eq!(xml.matches("<time-modification>").count(), 16);

    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let mut run = RunContext::default();
    run.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let report = engine
        .convert(xml.as_bytes(), InputFormat::MusicXml, None, &run)
        .unwrap();
    let snapshot =
        SourceSnapshot::new(DocumentId::new(), report.source.unwrap().into_bytes()).unwrap();
    let assets = work.path().join("assets");
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                point_and_click: false,
            },
            &assets,
            &run,
        )
        .unwrap();
    assert!(
        render.format_errors.is_empty(),
        "{:?}",
        render.format_errors
    );
    assert!(!render.pages.is_empty());
    let midi =
        ossia_score::parse_midi(&std::fs::read(assets.join(render.midi.unwrap().path)).unwrap())
            .unwrap();
    let ossia_score::MidiDivision::Ppqn { ticks_per_quarter } = midi.division else {
        panic!("expected MIDI ticks per quarter");
    };
    let mut actual: Vec<_> = midi
        .tracks
        .iter()
        .flat_map(|track| &track.notes)
        .map(|n| (n.note, n.time * 480, n.duration.unwrap() * 480))
        .collect();
    for (_, tick, duration) in &mut expected {
        *tick *= u64::from(ticks_per_quarter);
        *duration *= u64::from(ticks_per_quarter);
    }
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected);
}

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn silent_lead_in_keeps_pickup_separate_from_the_first_full_measure() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let xml = export(
        &engine,
        r#"\version "2.26.0"
\score { <<
  \new Devnull { \grace { s4*1040/225 } s1*1/1920 }
  \new Staff { \partial 8 \time 3/4 \tempo 4 = 120 c'8 | d'2. | e'2. | }
>> \layout {} }"#,
        &run,
    );
    validate_schema(&xml, work.path(), "delayed-pickup");
    let text = std::str::from_utf8(&xml).unwrap();
    let doc = Document::parse(text).unwrap();
    let bars = named(named(doc.root_element(), "part")[0], "measure");
    assert_eq!(bars.len(), 3);
    assert_eq!(bars[0].attribute("implicit"), Some("yes"));
    assert_eq!(bars[1].attribute("implicit"), None);
    let ly = ossia_musicxml2ly::convert(text, Default::default()).unwrap();
    assert_eq!(ossia_score::playback_lead_in_ms(&ly), 1040);
    assert!(ly.contains(r"\partial"), "{ly}");
}

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn exports_devnull_playback_tempos_at_score_positions() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let xml = export(
        &engine,
        r#"\version "2.26.0"
\score {
  <<
    \new Devnull {
      \grace { s4*1250/225 }
      s1*720/1920
      \once \omit Score.MetronomeMark \tempo 4 = 90
      s1*1200/1920
      \once \omit Score.MetronomeMark \tempo 4 = 108
      s1*1/1920
    }
    \new Staff { \tempo 4 = 132 c'1 | d'1 }
  >>
  \layout {}
}"#,
        &run,
    );
    validate_schema(&xml, work.path(), "playback-tempos");
    let source =
        ossia_musicxml2ly::convert(std::str::from_utf8(&xml).unwrap(), Default::default()).unwrap();
    assert!(source.contains(r"\grace { s4*1250/225 }"), "{source}");
    let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    let parts = named(doc.root_element(), "part");
    assert_eq!(parts.len(), 1);
    let bars = named(parts[0], "measure");
    assert_eq!(bars.len(), 2);
    let divisions: i64 = value(named(bars[0], "attributes")[0], "divisions")
        .parse()
        .unwrap();
    let mut tempos = Vec::new();
    for (index, bar) in bars.iter().enumerate() {
        assert_eq!(named(*bar, "note").len(), 1);
        for sound in bar.descendants().filter(|n| n.has_tag_name("sound")) {
            let direction = sound.parent().unwrap();
            let offset = named(direction, "offset").first().map_or(0, |n| {
                assert_eq!(n.attribute("sound"), Some("yes"));
                n.text().unwrap().parse::<i64>().unwrap()
            });
            tempos.push((index, offset, sound.attribute("tempo").unwrap()));
        }
    }
    assert_eq!(
        tempos,
        [(0, 0, "132"), (0, divisions * 3 / 2, "90"), (1, 0, "108")]
    );
}

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn exports_sustain_pedal_per_staff_with_precise_playback_offsets() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let source = r#"\version "2.26.0"
\score {
  \new PianoStaff <<
    \new Staff <<
      \new Voice { c''1 d''1 }
      \new Voice { s4*7/11 <>\sustainOn s4*37/11 <>\sustainOff <>\sustainOn s2 <>\sustainOff }
    >>
    \new Staff { \clef bass c1\sustainOn d1\sustainOff }
  >>
  \layout {}
}"#;
    let xml = export(&engine, source, &run);
    validate_schema(&xml, work.path(), "sustain");
    let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    let part = named(doc.root_element(), "part")[0];
    let bars = named(part, "measure");
    let divisions: i64 = value(named(bars[0], "attributes")[0], "divisions")
        .parse()
        .unwrap();
    let mut pedals = Vec::new();
    for (bar, measure) in bars.iter().enumerate() {
        for mark in measure.descendants().filter(|n| n.has_tag_name("pedal")) {
            let direction = mark.parent().unwrap().parent().unwrap();
            let offset = named(direction, "offset").first().map_or(0, |n| {
                assert_eq!(n.attribute("sound"), Some("yes"));
                n.text().unwrap().parse::<i64>().unwrap()
            });
            let staff = value(direction, "staff");
            let kind = mark.attribute("type").unwrap();
            assert_eq!(mark.attribute("number"), Some(staff));
            assert_eq!(
                named(direction, "sound")[0].attribute("damper-pedal"),
                Some(if kind == "start" { "yes" } else { "no" })
            );
            pedals.push((staff, bar, offset, kind));
        }
    }
    pedals.sort_by_key(|&(staff, bar, offset, _)| (staff, bar, offset));
    assert_eq!(
        pedals,
        [
            ("1", 0, divisions * 7 / 11, "start"),
            ("1", 1, 0, "stop"),
            ("1", 1, 0, "start"),
            ("1", 1, divisions * 2, "stop"),
            ("2", 0, 0, "start"),
            ("2", 1, 0, "stop"),
        ]
    );

    let reimported =
        ossia_musicxml2ly::convert(std::str::from_utf8(&xml).unwrap(), Default::default()).unwrap();
    let playback = |text: &str, name: &str| {
        let snapshot = SourceSnapshot::new(DocumentId::new(), text.as_bytes().to_vec()).unwrap();
        let assets = work.path().join(name);
        let rendered = engine
            .compile(
                &snapshot,
                &ossia_engine::CompileOptions {
                    formats: vec![ossia_engine::RenderFormat::Midi],
                    point_and_click: false,
                },
                &assets,
                &run,
            )
            .unwrap();
        let bytes = std::fs::read(assets.join(rendered.midi.unwrap().path)).unwrap();
        let mut midi = ossia_score::parse_midi(&bytes).unwrap();
        midi.sustain.sort_by_key(|e| (e.time, e.channel));
        (midi.division, midi.sustain)
    };
    let before = playback(source, "before");
    assert_eq!(before.1.len(), pedals.len());
    assert_eq!(playback(&reimported, "after"), before);
}

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn exports_marked_fragments_and_inline_signatures() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    for (name, source, tag, count) in [
        ("partial", r#"{ c'1 \partial 4 d'4 e'1 }"#, "measure", 3),
        ("attack", r#"{ c'2. d'2-. e'2. }"#, "staccato", 1),
        ("tremolo", r#"{ r2. c'2:32 d'2. }"#, "tremolo", 2),
        ("chord", r#"{ r2. <c' e'>2\arpeggio r2. }"#, "arpeggiate", 2),
        ("scaled", r#"{ c'8*4[ d'8*4] }"#, "beam", 0),
        ("mixed-beams", r#"{ c'8[ d'8*4 e'8] r4 }"#, "beam", 0),
        (
            "split-tuplet",
            r#"{ r2.. \tuplet 3/2 { c'8 d' e' } r2.. }"#,
            "tuplet",
            2,
        ),
        (
            "short-meter",
            r#"{ c'2 \time 2/4 d'4 e'4 f'2 }"#,
            "measure",
            3,
        ),
        ("scaled-accent", r#"{ c'8*4-> d'2 }"#, "accent", 1),
        ("meter", r#"{ c'4 \time 3/4 d'2 e'2. f'2. }"#, "time", 2),
        ("key", r#"{ c'4 \key g \major d'2. e'1 }"#, "key", 1),
    ] {
        let xml = export(&engine, source, &run);
        validate_schema(&xml, work.path(), name);
        let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
        validate_measure_timing(doc.root_element(), name);
        assert_eq!(
            doc.descendants().filter(|n| n.has_tag_name(tag)).count(),
            count,
            "{name}"
        );
        if matches!(name, "key" | "meter") {
            let change = doc
                .descendants()
                .rfind(|n| n.has_tag_name(tag))
                .unwrap()
                .parent()
                .unwrap();
            let seek = change.prev_sibling_element().unwrap();
            assert!(seek.has_tag_name("forward"));
            assert_eq!(
                value(seek, "duration"),
                doc.descendants()
                    .find(|n| n.has_tag_name("divisions"))
                    .unwrap()
                    .text()
                    .unwrap()
            );
        }
    }
}

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn optional_slur_recovery_keeps_pairs_and_reports_omissions() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    for source in [
        r#"{ c'4) d'( e') f'( }"#,
        r#"{ c'4\=1( d'\=2( e'\=1) f'\=3) }"#,
    ] {
        let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
        assert!(engine.export_musicxml(&snapshot, &run).is_err());
        let xml = engine
            .export_musicxml_with_options(&snapshot, &run, true)
            .unwrap();
        validate_schema(&xml, work.path(), "slur-recovery");
        let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
        assert_eq!(
            doc.descendants()
                .filter(|n| n.attribute("name") == Some("ossia:export-warning"))
                .count(),
            2
        );
        assert_eq!(
            doc.descendants()
                .filter(|n| n.has_tag_name("slur"))
                .map(|n| n.attribute("type").unwrap())
                .collect::<Vec<_>>(),
            ["start", "stop"]
        );
    }
}

#[path = "native_musicxml/expressions.rs"]
mod expressions;

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn native_musicxml_import_preserves_beamed_grace_attacks() {
    use ossia_engine::{CompileOptions, RenderFormat};
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let source = r#"\version "2.26.0"
        \score { \new Staff { c'4 \acciaccatura { d'32[ e'32] } f'2. } \layout {} \midi {} }"#;
    let xml = export(&engine, source, &run);
    let converted =
        ossia_musicxml2ly::convert(std::str::from_utf8(&xml).unwrap(), Default::default()).unwrap();
    let roundtrip = export(&engine, &converted, &run);
    let doc = Document::parse(std::str::from_utf8(&roundtrip).unwrap()).unwrap();
    let notes = doc
        .descendants()
        .filter(|n| n.has_tag_name("note"))
        .collect::<Vec<_>>();
    assert_eq!(notes.len(), 4);
    for (note, edge) in [(notes[1], "begin"), (notes[2], "end")] {
        assert_eq!(value(note, "type"), "32nd");
        assert_eq!(named(note, "grace").len(), 1);
        let beams = named(note, "beam");
        assert_eq!(beams.len(), 3);
        assert!(beams.iter().all(|b| b.text() == Some(edge)));
    }
    let playback = |ly: &str, name: &str| {
        let assets = work.path().join(name);
        let snapshot = SourceSnapshot::new(DocumentId::new(), ly.as_bytes().to_vec()).unwrap();
        let render = engine
            .compile(
                &snapshot,
                &CompileOptions {
                    formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                    point_and_click: false,
                },
                &assets,
                &run,
            )
            .unwrap();
        assert!(!render.pages.is_empty());
        let bytes = std::fs::read(assets.join(render.midi.unwrap().path)).unwrap();
        let midi = ossia_score::parse_midi(&bytes).unwrap();
        let notes = midi
            .tracks
            .iter()
            .flat_map(|t| &t.notes)
            .map(|n| (n.note, n.time, n.duration))
            .collect::<Vec<_>>();
        (midi.division, notes)
    };
    let original = playback(source, "original");
    assert_eq!(original.1.len(), 4);
    assert_eq!(playback(&converted, "converted"), original);
}

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn native_musicxml_import_keeps_meter_through_grace_group() {
    use ossia_engine::{CompileOptions, RenderFormat};

    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let xml = r#"<score-partwise><part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list>
      <part id="P1">
      <measure number="1"><attributes><divisions>1</divisions><time><beats>2</beats><beat-type>4</beat-type></time></attributes>
      <note><rest/><duration>2</duration><type>half</type></note></measure>
      <measure number="2"><attributes><time><beats>3</beats><beat-type>4</beat-type></time></attributes>
      <note><grace/><pitch><step>D</step><octave>4</octave></pitch><type>32nd</type></note>
      <note><grace/><pitch><step>E</step><octave>4</octave></pitch><type>32nd</type></note>
      <note><pitch><step>F</step><octave>4</octave></pitch><duration>3</duration><type>half</type><dot/></note></measure>
      <measure number="3"><attributes><time><beats>2</beats><beat-type>4</beat-type></time></attributes>
      <note><rest/><duration>2</duration><type>half</type></note></measure>
      </part></score-partwise>"#;
    let source = ossia_musicxml2ly::convert(xml, Default::default()).unwrap()
        .replace(r"\layout {", r#"\layout { \context { \Staff \override TimeSignature.output-attributes = #'((class . "meter")) }"#);
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let assets = work.path().join("assets");
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                point_and_click: false,
            },
            &assets,
            &run,
        )
        .unwrap();
    let svg = std::fs::read_to_string(assets.join(&render.pages[0].artifact.path)).unwrap();
    assert_eq!(svg.matches("class=\"meter\"").count(), 3, "{source}");
    let bytes = std::fs::read(assets.join(render.midi.unwrap().path)).unwrap();
    let midi = ossia_score::parse_midi(&bytes).unwrap();
    let ossia_score::MidiDivision::Ppqn { ticks_per_quarter } = midi.division else {
        panic!()
    };
    let beat = u64::from(ticks_per_quarter);
    assert_eq!(
        midi.time_signatures
            .iter()
            .map(|m| (m.tick, m.numerator, m.denominator))
            .collect::<Vec<_>>(),
        [(0, 2, 4), (2 * beat, 3, 4), (5 * beat, 2, 4)]
    );
}
