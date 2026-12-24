use super::*;

fn drum_number<'a>(part: Node<'a, '_>, note: Node<'a, '_>) -> &'a str {
    assert!(named(note, "pitch").is_empty());
    let id = named(note, "instrument")[0].attribute("id").unwrap();
    let instrument = named(part, "score-instrument")
        .into_iter()
        .find(|node| node.attribute("id") == Some(id))
        .unwrap();
    assert!(!value(instrument, "instrument-name").is_empty());
    let midi = named(part, "midi-instrument")
        .into_iter()
        .find(|node| node.attribute("id") == Some(id))
        .unwrap();
    assert_eq!(value(midi, "midi-channel"), "10");
    value(midi, "midi-unpitched")
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_musicxml_exports_drum_chords() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let xml = export(
        &engine,
        r#"\version "2.26.0"
\drums { <bd hh>8 hh <sn hh> hh <bd hh> hh <sn hh> hh | }"#,
        &run,
    );
    validate_schema(&xml, work.path(), "drum-chords");
    let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    let score = doc.root_element();
    validate_measure_timing(score, "drum-chords");
    let kit = named(named(score, "part-list")[0], "score-part")[0];
    assert_eq!(named(kit, "score-instrument").len(), 3);
    assert_eq!(named(kit, "midi-instrument").len(), 3);
    let bar = named(named(score, "part")[0], "measure")[0];
    assert_eq!(
        value(named(named(bar, "attributes")[0], "clef")[0], "sign"),
        "percussion"
    );
    let notes = named(bar, "note");
    assert_eq!(notes.len(), 12);
    assert_eq!(
        notes
            .iter()
            .filter(|n| !named(**n, "chord").is_empty())
            .count(),
        4
    );
    let mut numbers = Vec::new();
    for note in notes {
        assert_eq!(value(note, "stem"), "down");
        let number = drum_number(kit, note);
        numbers.push(number);
        let display = named(note, "unpitched")[0];
        let expected = match number {
            "37" => ("F", "4", "normal"),
            "39" => ("C", "5", "normal"),
            "43" => ("E", "5", "x"),
            _ => panic!("unexpected midi-unpitched {number}"),
        };
        assert_eq!(
            (
                value(display, "display-step"),
                value(display, "display-octave"),
                value(note, "notehead")
            ),
            expected
        );
    }
    numbers.sort_unstable();
    assert_eq!(
        numbers,
        ["37", "37", "39", "39", "43", "43", "43", "43", "43", "43", "43", "43"]
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_musicxml_exports_drums_in_mixed_score() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let xml = export(
        &engine,
        r#"\version "2.26.0"
\score {
  \new StaffGroup <<
    \new PianoStaff << \new Staff { c'1 } \new Staff { \clef bass c,1 } >>
    \new DrumStaff \with { instrumentName = "Kit" } <<
      \new DrumVoice \drummode { \voiceOne \grace { sn16 } hh4 hhc hho hhho }
      \new DrumVoice \drummode { \voiceTwo bd4-> hhp8 bd r2 }
    >>
  >>
  \layout {}
  \midi {}
}"#,
        &run,
    );
    validate_schema(&xml, work.path(), "drums-in-ensemble");
    let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    let score = doc.root_element();
    validate_measure_timing(score, "drums-in-ensemble");
    let parts = named(score, "part");
    let definitions = named(named(score, "part-list")[0], "score-part");
    assert_eq!(parts.len(), 2);
    assert_eq!(definitions.len(), 2);
    assert!(named(definitions[0], "score-instrument").is_empty());
    assert_eq!(
        parts[0]
            .descendants()
            .filter(|n| n.has_tag_name("pitch"))
            .count(),
        2
    );
    let kit = definitions[1];
    assert_eq!(value(kit, "part-name"), "Kit");
    let bar = named(parts[1], "measure")[0];
    let notes: Vec<_> = named(bar, "note")
        .into_iter()
        .filter(|n| named(*n, "rest").is_empty())
        .collect();
    assert_eq!(
        notes
            .iter()
            .map(|n| drum_number(kit, *n))
            .collect::<Vec<_>>(),
        ["39", "43", "43", "47", "47", "37", "45", "37"]
    );
    assert_eq!(named(kit, "score-instrument").len(), 7);
    for (index, note) in notes.iter().enumerate() {
        assert_eq!(value(*note, "voice"), if index < 5 { "1" } else { "2" });
        assert_eq!(value(*note, "stem"), if index < 5 { "up" } else { "down" });
    }
    assert!(notes[0].descendants().any(|n| n.has_tag_name("grace")));
    assert_eq!(technique(notes[1]), None);
    assert_eq!(technique(notes[2]), Some(("stopped", "above")));
    assert_eq!(technique(notes[3]), Some(("open-string", "above")));
    assert_eq!(technique(notes[4]), None);
    assert_eq!(value(notes[4], "notehead"), "circle-x");
    assert!(notes[5].descendants().any(|n| n.has_tag_name("accent")));
}

fn technique<'a>(note: Node<'a, '_>) -> Option<(&'a str, &'a str)> {
    note.descendants()
        .find(|n| n.has_tag_name("technical"))
        .and_then(|technical| technical.first_element_child())
        .map(|mark| (mark.tag_name().name(), mark.attribute("placement").unwrap()))
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_musicxml_exports_kit_spellings_and_scopes_instruments_by_part() {
    use ossia_midi2xml::{
        write_musicxml_with_pickup, NotationInstrument, QuantizedNote, TimeSignature,
    };
    use ossia_types::DrumSound;
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let strokes = DrumSound::ALL
        .iter()
        .map(|d| format!("{}4", d.lily()))
        .collect::<Vec<_>>()
        .join(" ");
    let source = format!(
        r#"\version "2.26.0"
\score {{ <<
  \new DrumStaff \drummode {{ {strokes} }}
  \new DrumStaff \drummode {{ <\parenthesize sn hh>4 bd4~ bd4 r4 }}
>> }}"#
    );
    let xml = export(&engine, &source, &run);
    validate_schema(&xml, work.path(), "two-kits");
    let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    let score = doc.root_element();
    let definitions = named(named(score, "part-list")[0], "score-part");
    let parts = named(score, "part");
    let kit = definitions[0];
    let instruments = named(kit, "score-instrument");
    assert_eq!(instruments.len(), DrumSound::ALL.len());
    let notes = parts[0]
        .descendants()
        .filter(|n| n.has_tag_name("note"))
        .collect::<Vec<_>>();
    assert_eq!(notes.len(), DrumSound::ALL.len());

    // MIDI retains one canonical spelling per key. Use one chord in each voice.
    let hits = (0..128)
        .filter_map(DrumSound::from_midi)
        .map(|drum| QuantizedNote {
            pitch: drum.midi(),
            velocity: 90,
            start_tick: 0,
            end_tick: 480,
            piano_staff: None,
            staccato: false,
        })
        .collect::<Vec<_>>();
    let midi = write_musicxml_with_pickup(
        &hits,
        &[TimeSignature {
            tick: 0,
            numerator: 1,
            denominator: 4,
        }],
        0,
        NotationInstrument::Drums,
    )
    .unwrap();
    validate_schema(midi.as_bytes(), work.path(), "midi-kit");
    let midi_doc = Document::parse(&midi).unwrap();
    let midi_score = midi_doc.root_element();
    let midi_kit = named(named(midi_score, "part-list")[0], "score-part")[0];
    let midi_bar = named(named(midi_score, "part")[0], "measure")[0];
    let midi_notes = named(midi_bar, "note")
        .into_iter()
        .map(|note| (drum_number(midi_kit, note), note))
        .collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(midi_notes.len(), hits.len());
    let native_clef = parts[0]
        .descendants()
        .find(|n| n.has_tag_name("clef"))
        .unwrap();
    let midi_clef = named(named(midi_bar, "attributes")[0], "clef")[0];
    for tag in ["sign", "line"] {
        assert_eq!(value(midi_clef, tag), value(native_clef, tag));
    }

    for (&note, drum) in notes.iter().zip(DrumSound::ALL) {
        let id = named(note, "instrument")[0].attribute("id").unwrap();
        let definition = instruments
            .iter()
            .find(|n| n.attribute("id") == Some(id))
            .unwrap();
        assert_eq!(value(*definition, "instrument-name"), drum.name());
        assert_eq!(drum_number(kit, note), (drum.midi() + 1).to_string());
        assert_eq!(value(note, "notehead"), drum.notehead());

        if *drum == DrumSound::SplashHiHat {
            assert_eq!(technique(note), Some(("open-string", "below")));
        }
        if DrumSound::from_midi(drum.midi()) == Some(*drum) {
            let generated = midi_notes[drum_number(kit, note)];
            assert_eq!(value(generated, "notehead"), value(note, "notehead"));
            for tag in ["display-step", "display-octave"] {
                assert_eq!(
                    value(named(generated, "unpitched")[0], tag),
                    value(named(note, "unpitched")[0], tag),
                    "{drum:?} {tag}"
                );
            }
            assert_eq!(technique(generated), technique(note), "{drum:?}");
        }
    }
    let notes = named(named(parts[1], "measure")[0], "note");
    assert_eq!(drum_number(definitions[1], notes[0]), "39");
    assert_eq!(
        named(notes[0], "notehead")[0].attribute("parentheses"),
        Some("yes")
    );
    assert_eq!(
        named(notes[1], "notehead")[0].attribute("parentheses"),
        None
    );
    assert_eq!(named(notes[2], "tie")[0].attribute("type"), Some("start"));
    assert_eq!(named(notes[3], "tie")[0].attribute("type"), Some("stop"));
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_musicxml_declares_only_explicit_stable_programs_alongside_drums() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let xml = export(
        &engine,
        r#"\version "2.26.0"
\score { <<
  \new Staff \with { instrumentName = "Lead" midiInstrument = "Alto Sax" } { c'1 }
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff { c'1 } \new Staff { \clef bass c1 }
  >>
  \new DrumStaff \drummode { bd1 }
  \new Staff \with { instrumentName = "flute" } { c'1 }
  \new Staff \with { midiInstrument = "unknown" } { c'1 }
  \new Staff { \set Staff.midiInstrument = "flute" c'2 \set Staff.midiInstrument = "violin" d'2 }
  \new Staff <<
    \new Voice \with { midiInstrument = "violin" } { \voiceOne c'1 }
    \new Voice \with { midiInstrument = "flute" } { \voiceTwo g1 }
  >>
  \new PianoStaff << \new Staff \with { midiInstrument = "acoustic grand" } { c'1 } \new Staff { c1 } >>
>> }"#,
        &run,
    );
    validate_schema(&xml, work.path(), "melodic-programs-and-drums");
    let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    let score = doc.root_element();
    let definitions = named(named(score, "part-list")[0], "score-part");
    assert_eq!(definitions.len(), 8);
    assert_eq!(value(definitions[0], "part-name"), "Lead");
    for (part, name, program) in [
        (definitions[0], "alto sax", "66"),
        (definitions[1], "acoustic grand", "1"),
    ] {
        let instruments = named(part, "score-instrument");
        let midi = named(part, "midi-instrument");
        assert_eq!((instruments.len(), midi.len()), (1, 1));
        assert_eq!(value(instruments[0], "instrument-name"), name);
        assert_eq!(
            midi[0].attribute("id"),
            Some(instruments[0].attribute("id").unwrap())
        );
        assert_eq!(value(midi[0], "midi-program"), program);
        assert!(named(midi[0], "midi-channel").is_empty());
    }
    let kit = named(score, "part")[2];
    let kick = named(named(kit, "measure")[0], "note")[0];
    assert_eq!(drum_number(definitions[2], kick), "37");
    for part in &definitions[3..] {
        assert!(named(*part, "score-instrument").is_empty());
        assert!(named(*part, "midi-instrument").is_empty());
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn drum_styles_keep_positions_separate_from_midi_identity() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, work.path(), &run).unwrap();
    let xml = export(
        &engine,
        r#" <<
      \new DrumStaff \with {
        \override StaffSymbol.line-count = #1
        drumStyleTable = #(alist->hash-table '((cabasa cross #f 0) (maracas () #f 0)))
      } \drummode { cab4 mar <cab mar>2 }
      \new DrumStaff \with { drumStyleTable = #agostini-drums-style } \drummode { bd1 }
    >>"#,
        &run,
    );
    validate_schema(&xml, work.path(), "drum-style");
    let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    let score = doc.root_element();
    validate_measure_timing(score, "drum-style");
    let kits = named(named(score, "part-list")[0], "score-part");
    let parts = named(score, "part");
    let first = named(parts[0], "measure")[0];
    let attrs = named(first, "attributes")[0];
    assert_eq!(value(named(attrs, "staff-details")[0], "staff-lines"), "1");
    assert_eq!(value(named(attrs, "clef")[0], "line"), "1");
    let strokes = named(first, "note");
    assert_eq!(strokes.len(), 4);
    for (n, (key, head)) in
        strokes
            .into_iter()
            .zip([("70", "x"), ("71", "normal"), ("70", "x"), ("71", "normal")])
    {
        assert_eq!(drum_number(kits[0], n), key);
        assert_eq!(value(n, "notehead"), head);
        let u = named(n, "unpitched")[0];
        assert_eq!(value(u, "display-step"), "B");
        assert_eq!(value(u, "display-octave"), "4");
    }
    let bass = named(named(parts[1], "measure")[0], "note")[0];
    assert_eq!(drum_number(kits[1], bass), "37");
    assert_eq!(value(named(bass, "unpitched")[0], "display-step"), "D");
}
