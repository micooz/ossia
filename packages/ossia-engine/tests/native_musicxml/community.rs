// Original excerpts exercising cases from python-ly/tests/test_xml_files,
// xvb8/ly-to-musicxml/tests/fixtures and uliska/ly2xml/test-files.
use super::*;

fn check(label: &str, source: &str, inspect: impl FnOnce(Node<'_, '_>)) {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let bytes = export(&engine, source, &run);
    validate_schema(&bytes, work.path(), label);
    let doc = Document::parse(std::str::from_utf8(&bytes).unwrap()).unwrap();
    let root = doc.root_element();
    validate_measure_timing(root, label);
    let parts = named(root, "part");
    assert_eq!(parts.len(), 1);
    inspect(parts[0]);
}

fn elements<'a, 'b>(node: Node<'a, 'b>, tag: &str) -> Vec<Node<'a, 'b>> {
    node.descendants().filter(|n| n.has_tag_name(tag)).collect()
}

fn texts<'a>(node: Node<'a, '_>, tag: &str) -> Vec<&'a str> {
    elements(node, tag)
        .into_iter()
        .map(|n| n.text().unwrap())
        .collect()
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn duration_shorthand_repeats_each_chord_head_without_advancing_twice() {
    check(
        "chord_duration",
        r"{ \time 3/4 <d' a'>4 8 8 4 | 2 8 r8 }",
        |part| {
            let measures = named(part, "measure");
            assert_eq!(measures.len(), 2);
            for (bar, types) in measures.into_iter().zip([
                &["quarter", "eighth", "eighth", "quarter"][..],
                &["half", "eighth"][..],
            ]) {
                let notes = named(bar, "note");
                for (pair, kind) in notes.as_chunks::<2>().0.iter().zip(types) {
                    assert!(named(pair[0], "chord").is_empty());
                    assert_eq!(named(pair[1], "chord").len(), 1);
                    assert_eq!(value(pair[0], "duration"), value(pair[1], "duration"));
                    for note in pair {
                        assert_eq!(value(*note, "type"), *kind);
                    }
                }
                assert_eq!(texts(bar, "step"), ["D", "A"].repeat(types.len()));
            }
            assert_eq!(elements(part, "rest").len(), 1);
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn modal_keys_and_meter_changes_without_bar_checks() {
    check(
        "church_modes",
        r"{ \key g \major g'1 \time 3/4 \key g \dorian g'2 a'4 \time 2/4 \key g \mixolydian b'2 }",
        |part| {
            let bars = named(part, "measure");
            assert_eq!(bars.len(), 3);
            for (bar, (beats, fifths, mode)) in bars.into_iter().zip([
                ("4", "1", "major"),
                ("3", "-1", "dorian"),
                ("2", "0", "mixolydian"),
            ]) {
                assert_eq!(texts(bar, "beats"), [beats]);
                assert_eq!(texts(bar, "beat-type"), ["4"]);
                assert_eq!(texts(bar, "fifths"), [fifths]);
                assert_eq!(texts(bar, "mode"), [mode]);
            }
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn tie_enters_a_triplet_across_the_barline() {
    check(
        "tuplet",
        r"{ r2. e'4~ | \tuplet 3/2 { e'8 f' g' } a'2. }",
        |part| {
            let notes = elements(part, "note");
            assert_eq!(notes.len(), 6);
            for (note, side) in [(notes[1], "start"), (notes[2], "stop")] {
                for tag in ["tie", "tied"] {
                    let marks = elements(note, tag);
                    assert_eq!(marks.len(), 1);
                    assert_eq!(marks[0].attribute("type"), Some(side));
                }
            }
            assert_eq!(texts(part, "actual-notes"), ["3"; 3]);
            assert_eq!(texts(part, "normal-notes"), ["2"; 3]);
            for (note, side) in [(notes[2], "start"), (notes[4], "stop")] {
                assert_eq!(elements(note, "tuplet")[0].attribute("type"), Some(side));
            }
            let quarter = value(notes[1], "duration").parse::<u32>().unwrap();
            for note in &notes[2..5] {
                assert_eq!(
                    value(*note, "duration").parse::<u32>().unwrap() * 3,
                    quarter
                );
            }
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn simultaneous_slurs_remain_paired_with_their_own_voice() {
    check(
        "merge_voice_slurs",
        r"\new Staff << { g'2( a'4 b') } \\ { c'4( d' e'2) } >>",
        |part| {
            assert_eq!(elements(part, "backup").len(), 1);
            assert_eq!(elements(part, "note").len(), 6);
            let mut numbers = std::collections::BTreeSet::new();
            for (voice, pitches) in [("1", ["G", "A", "B"]), ("2", ["C", "D", "E"])] {
                let notes: Vec<_> = elements(part, "note")
                    .into_iter()
                    .filter(|n| value(*n, "voice") == voice)
                    .collect();
                assert_eq!(
                    notes
                        .iter()
                        .map(|n| texts(*n, "step")[0])
                        .collect::<Vec<_>>(),
                    pitches
                );
                let start = elements(notes[0], "slur")[0];
                let stop = elements(notes[2], "slur")[0];
                assert_eq!(start.attribute("type"), Some("start"));
                assert_eq!(stop.attribute("type"), Some("stop"));
                assert_eq!(start.attribute("number"), stop.attribute("number"));
                assert!(numbers.insert(start.attribute("number").unwrap()));
            }
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn long_values_survive_changes_to_large_meters() {
    check(
        "export_demo",
        r"{ \time 8/4 f'\breve \time 16/4 a'\longa \time 3/8 g'4. }",
        |part| {
            assert_eq!(texts(part, "type"), ["breve", "long", "quarter"]);
            assert_eq!(texts(part, "beats"), ["8", "16", "3"]);
            assert_eq!(texts(part, "step"), ["F", "A", "G"]);
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn named_tempo_and_minor_key_keep_playback_and_spelling() {
    check(
        "minimal",
        r#"{ \tempo "Lento" 4 = 56 \key f \minor f'4\pp aes' bes' c'' }"#,
        |part| {
            assert_eq!(texts(part, "words"), ["Lento"]);
            assert_eq!(texts(part, "per-minute"), ["56"]);
            assert_eq!(elements(part, "sound")[0].attribute("tempo"), Some("56"));
            assert_eq!(texts(part, "mode"), ["minor"]);
            assert_eq!(texts(part, "fifths"), ["-4"]);
            assert_eq!(texts(part, "step"), ["F", "A", "B", "C"]);
            assert_eq!(texts(part, "alter"), ["-1", "-1"]);
            assert_eq!(elements(part, "pp").len(), 1);
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn explicit_stem_directions_stop_at_neutral() {
    check(
        "stem",
        r"{ \stemDown c'8[ d'] \stemUp e''4 \stemNeutral f'2 }",
        |part| {
            let notes = elements(part, "note");
            assert_eq!(texts(part, "stem"), ["down", "down", "up"]);
            assert!(named(notes[3], "stem").is_empty());
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn breaths_follow_the_previous_note_even_at_a_barline() {
    check(
        "breathe",
        r"{ d'2. \breathe <e' g'>4 \breathe | f'1 }",
        |part| {
            let notes = elements(part, "note");
            assert_eq!(elements(part, "breath-mark").len(), 2);
            for note in [notes[0], notes[1]] {
                assert_eq!(elements(note, "breath-mark").len(), 1);
            }
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn breath_on_a_split_note_stays_with_its_release() {
    check("split_breath", r"{ c'2 d'1 \breathe e'2 }", |part| {
        let notes = elements(part, "note");
        assert_eq!(texts(part, "step"), ["C", "D", "D", "E"]);
        assert_eq!(elements(part, "breath-mark").len(), 1);
        assert_eq!(elements(notes[2], "breath-mark").len(), 1);
        assert_eq!(elements(notes[2], "tie")[0].attribute("type"), Some("stop"));
    });
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn navigation_glyphs_are_visual_marks_and_literal_names_stay_text() {
    check(
        "navigation_marks",
        r#"{ \mark "scripts.coda" c'1
        \mark \markup { \musicglyph "scripts.segno" } d'1
        \mark \markup { \musicglyph "scripts.coda" } }"#,
        |part| {
            assert_eq!(texts(part, "rehearsal"), ["scripts.coda"]);
            assert_eq!(elements(part, "segno").len(), 1);
            assert_eq!(elements(part, "coda").len(), 1);
            assert!(elements(part, "sound").is_empty());
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn parallel_nested_voltas_share_one_pair_of_repeat_signs() {
    check(
        "parallel_voltas",
        r"\new PianoStaff <<
        \new Staff { \repeat volta 2 { c''1 \repeat volta 3 { d''1 e''1 } f''1 } }
        \new Staff { \repeat volta 2 { c1 \repeat volta 3 { d1 e1 } f1 } }
    >>",
        |part| {
            let bars = named(part, "measure");
            assert_eq!(bars.len(), 4);
            assert_eq!(elements(part, "repeat").len(), 4);
            for (bar, (direction, times)) in bars.into_iter().zip([
                ("forward", None),
                ("forward", None),
                ("backward", Some("3")),
                ("backward", Some("2")),
            ]) {
                let repeat = elements(bar, "repeat")[0];
                assert_eq!(repeat.attribute("direction"), Some(direction));
                assert_eq!(repeat.attribute("times"), times);
            }
        },
    );
}
