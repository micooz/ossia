use crate::{
    quantize_drums, write_musicxml_parts_with_keys, KeySignature, NotationGrid, NotationInstrument,
    NotationPart, PerformanceNote, QuantizedNote, TimeSignature,
};

fn xml(events: &[(u64, u8, u8)], ensemble: bool) -> String {
    let grid = NotationGrid::new(vec![0., 0.5], vec![0., 1.]).unwrap();
    let notes = events
        .iter()
        .map(|&(tick, pitch, velocity)| {
            let start_seconds = tick as f64 / 960.;
            PerformanceNote {
                pitch,
                start_seconds,
                end_seconds: start_seconds + 0.01,
                velocity,
            }
        })
        .collect::<Vec<_>>();
    let meter = [TimeSignature {
        tick: 0,
        numerator: 4,
        denominator: 4,
    }];
    let drums = quantize_drums(&grid, &notes, &meter, 0).unwrap();
    let piano = [QuantizedNote {
        pitch: 36,
        velocity: 90,
        start_tick: 0,
        end_tick: 2400,
        piano_staff: None,
        staccato: false,
    }];
    let mut parts = Vec::new();
    if ensemble {
        parts.push(NotationPart {
            notes: &piano,
            instrument: NotationInstrument::Piano,
            staves: None,
        });
    }
    parts.push(NotationPart {
        notes: &drums.notes,
        instrument: NotationInstrument::Drums,
        staves: None,
    });
    write_musicxml_parts_with_keys(
        &parts,
        &meter,
        0,
        None,
        &[(0, 120.)],
        &[KeySignature {
            tick: 0,
            fifths: -3,
            minor: true,
        }],
    )
    .unwrap()
}

fn child<'a>(node: roxmltree::Node<'a, '_>, name: &str) -> &'a str {
    node.children()
        .find(|c| c.has_tag_name(name))
        .unwrap()
        .text()
        .unwrap()
}

#[test]
fn rock_kit_joins_piano_without_sharing_pitches_or_key_signature() {
    let mut events = (0..8).map(|i| (i * 240, 42, 100)).collect::<Vec<_>>();
    events.extend([
        (0, 36, 100),
        (480, 38, 100),
        (960, 36, 100),
        (1440, 38, 100),
    ]);
    let xml = xml(&events, true);
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let parts = doc
        .descendants()
        .filter(|n| n.has_tag_name("part"))
        .collect::<Vec<_>>();
    assert_eq!(parts.len(), 2);
    for part in &parts {
        assert_eq!(
            part.children()
                .filter(|n| n.has_tag_name("measure"))
                .count(),
            2
        );
    }
    assert!(parts[0].descendants().any(|n| n.has_tag_name("key")));
    assert!(!parts[1]
        .descendants()
        .any(|n| n.has_tag_name("key") || n.has_tag_name("pitch")));
    assert_eq!(xml.matches("<score-instrument ").count(), 3);
    assert_eq!(xml.matches("<chord/>").count(), 2);
    let mut hits = Vec::new();
    for note in parts[1].descendants().filter(|n| n.has_tag_name("note")) {
        let Some(display) = note.children().find(|c| c.has_tag_name("unpitched")) else {
            continue;
        };
        let id = note
            .children()
            .find(|c| c.has_tag_name("instrument"))
            .unwrap()
            .attribute("id")
            .unwrap();
        assert!(id.starts_with("P2-"));
        let midi = doc
            .descendants()
            .find(|n| n.has_tag_name("midi-instrument") && n.attribute("id") == Some(id))
            .unwrap();
        assert_eq!(child(midi, "midi-channel"), "10");
        let key = child(midi, "midi-unpitched").parse::<u8>().unwrap() - 1;
        let expected = match key {
            36 => ("F", "4", "down", "2", "normal"),
            38 => ("C", "5", "up", "1", "normal"),
            42 => ("E", "5", "up", "1", "x"),
            _ => panic!("unexpected drum: {key}"),
        };
        assert_eq!(
            (
                child(display, "display-step"),
                child(display, "display-octave"),
                child(note, "stem"),
                child(note, "voice"),
                child(note, "notehead")
            ),
            expected
        );
        hits.push(key);
    }
    hits.sort();
    assert_eq!(hits, [36, 36, 38, 38, 42, 42, 42, 42, 42, 42, 42, 42]);
}

#[test]
fn repeated_kits_and_melodies_keep_part_local_instrument_references() {
    let notes = [36, 46].map(|pitch| QuantizedNote {
        pitch,
        velocity: 90,
        start_tick: 0,
        end_tick: 480,
        piano_staff: None,
        staccato: false,
    });
    let parts = [
        NotationInstrument::Drums,
        NotationInstrument::Flute,
        NotationInstrument::Drums,
        NotationInstrument::Violin,
    ]
    .map(|instrument| NotationPart {
        notes: &notes,
        instrument,
        staves: None,
    });
    let meter = [TimeSignature {
        tick: 0,
        numerator: 4,
        denominator: 4,
    }];
    let title = r#"P1 & <part-list> "I1""#;
    let xml =
        write_musicxml_parts_with_keys(&parts, &meter, 0, Some(title), &[(0, 120.)], &[]).unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let elements = |tag: &'static str| doc.descendants().filter(move |n| n.has_tag_name(tag));
    assert_eq!(elements("work-title").count(), 1);
    assert_eq!(elements("work-title").next().unwrap().text(), Some(title));
    assert_eq!(elements("sound").count(), 1);
    let ids = |tag| {
        elements(tag)
            .map(|n| n.attribute("id").unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids("score-part"), ["P1", "P2", "P3", "P4"]);
    assert_eq!(ids("part"), ids("score-part"));
    assert_eq!(
        ids("score-instrument"),
        ["P1-D36", "P1-D46", "I2", "P3-D36", "P3-D46", "I4"]
    );
    assert_eq!(ids("midi-instrument"), ids("score-instrument"));
    // The hand voice precedes the pedal voice in each kit.
    assert_eq!(ids("instrument"), ["P1-D46", "P1-D36", "P3-D46", "P3-D36"]);
}

#[test]
fn missing_hand_voice_does_not_create_a_second_voice_for_rests() {
    let xml = xml(&[(240, 36, 100), (480, 44, 100)], false);
    assert!(!xml.contains("<voice>1</voice>"), "{xml}");
    assert!(!xml.contains("<backup>"));
    assert_eq!(xml.matches("<stem>down").count(), 2);
}

#[test]
fn shuffle_and_triplets_sum_to_full_bars_in_both_voices() {
    let xml = xml(
        &[
            (0, 42, 100),
            (320, 42, 100),
            (480, 38, 100),
            (640, 38, 100),
            (800, 38, 100),
            (0, 36, 100),
            (320, 36, 100),
        ],
        false,
    );
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let mut durations = [0u64; 2];
    for note in doc.descendants().filter(|n| n.has_tag_name("note")) {
        let voice = child(note, "voice").parse::<usize>().unwrap();
        durations[voice - 1] += child(note, "duration").parse::<u64>().unwrap();
    }
    assert_eq!(durations, [1920; 2]);
    assert_eq!(xml.matches("<tuplet type=\"start\"").count(), 3);
    assert_eq!(xml.matches("<tuplet type=\"stop\"").count(), 3);
    assert!(!xml.contains("<tie "));
}

#[test]
fn only_distinct_strokes_of_the_same_drum_imply_dynamic_contrasts() {
    let marked = xml(
        &[
            (0, 38, 24),
            (240, 38, 115),
            (480, 46, 100),
            (720, 40, 24),
            (960, 40, 90),
            (1200, 46, 24),
        ],
        false,
    );
    assert_eq!(marked.matches("parentheses=\"yes\"").count(), 2);
    assert!(marked.contains("<accent/>"));
    assert!(marked.contains(r#"<open-string placement="above"/>"#));
    let uniform = xml(&[(0, 38, 120), (240, 38, 120), (480, 42, 20)], false);
    assert!(!uniform.contains("parentheses="));
    assert!(!uniform.contains("<accent/>"));
}
