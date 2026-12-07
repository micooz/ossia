use super::*;
use crate::copisteria::score::PageGeometry;
use crate::copisteria::{
    MeasureAnnotations, MeasureState, NotatedEvent, ScoreMeasure, ScorePart, ScoreStaff, VoiceItem,
    Voices,
};
use num_rational::Ratio;

fn note(symbol: usize, step: char, tie: bool, alter: i32) -> NotatedEvent {
    NotatedEvent {
        symbol,
        x: symbol as f64 * 10.0,
        kind: EventKind::Note,
        note_type: "quarter".into(),
        dots: 0,
        voice: 1,
        chord: false,
        grace: "none".into(),
        tuplet: "none".into(),
        step: Some(step),
        octave: Some(4),
        alter,
        accidental: None,
        tie,
        unpitched: false,
        stem: None,
        marks: vec![],
        onset: None,
        onset_probability: 0.0,
        rhythm_evidence: None,
        copied: false,
    }
}

fn score(curve: Option<[f64; 4]>, far: bool, intervening: bool) -> ScoreAssembly {
    let mut events = vec![note(0, 'F', true, 1)];
    if intervening {
        events.push(note(1, 'C', false, 0));
    }
    let end_id = if intervening { 2 } else { 1 };
    events.push(note(end_id, 'F', false, 0));
    let items = (0..events.len())
        .map(|i| VoiceItem {
            event: Some(i),
            duration: Ratio::from_integer(1),
            tuplet_mark: None,
        })
        .collect();
    let staff = ScoreStaff {
        page: 0,
        spacing: 1.0,
        state: MeasureState::default(),
        annotations: MeasureAnnotations::default(),
        events,
        voices: Voices {
            items: BTreeMap::from([(1, items)]),
            scores: vec![],
        },
    };
    let mut symbols = vec![([0.0, 10.0, 1.0, 11.0], Some(0))];
    if intervening {
        symbols.push(([4.0, 10.0, 5.0, 11.0], Some(0)));
    }
    let start = if far { 12.0 } else { 3.0 };
    symbols.push(([start, 10.0, start + 1.0, 11.0], Some(0)));
    let curves = if let Some(bounds) = curve {
        let i = symbols.len();
        symbols.push((bounds, Some(0)));
        vec![i]
    } else {
        vec![]
    };
    ScoreAssembly {
        parts: vec![ScorePart {
            measures: vec![ScoreMeasure {
                staves: vec![Some(staff)],
            }],
            positions: vec![0],
            states: vec![MeasureState::default()],
            previous_events: vec![None],
        }],
        page_count: 1,
        geometry: vec![PageGeometry {
            symbols,
            staves: vec![(1.0, 20.0, Some(0))],
            curves,
            beams: vec![],
            arpeggios: vec![],
            spanners: vec![],
            staff_midpoints: vec![10.0],
        }],
    }
}

#[test]
fn ties_follow_pitch_and_propagate_accidentals() {
    let result = resolve_ties(&score(None, false, false));
    assert!(result[&Location(0, 0, 0, 0)].start);
    assert!(result[&Location(0, 0, 0, 1)].stop);
    assert_eq!(result[&Location(0, 0, 0, 1)].alter, Some(1));
}

#[test]
fn distant_or_slurred_notes_are_not_assumed_tied() {
    assert!(resolve_ties(&score(None, true, true)).is_empty());
    assert!(resolve_ties(&score(Some([0.5, 10.5, 1.2, 11.0]), false, false)).is_empty());
    let drawn = resolve_ties(&score(Some([0.5, 10.5, 3.2, 11.0]), false, false));
    assert!(drawn[&Location(0, 0, 0, 0)].start);
    assert!(drawn[&Location(0, 0, 0, 1)].stop);
}

#[test]
fn slur_curve_attaches_to_its_endpoint_notes() {
    let mut input = score(Some([0.5, 8.0, 3.5, 10.0]), false, true);
    input.parts[0].measures[0].staves[0]
        .as_mut()
        .unwrap()
        .events[0]
        .tie = false;
    let ties = resolve_ties(&input);
    let slurs = super::super::slurs::resolve_slurs(&input, &ties).unwrap();
    assert_eq!(slurs[&Location(0, 0, 0, 0)], vec![("start", 1)]);
    assert_eq!(slurs[&Location(0, 0, 0, 2)], vec![("stop", 1)]);
}

#[test]
fn arpeggio_is_attached_only_to_notes_within_its_bounds() {
    let mut input = score(None, false, false);
    let page = &mut input.geometry[0];
    page.symbols.push(([-1.0, 9.0, 0.0, 12.0], Some(0)));
    page.arpeggios.push(2);
    let arpeggios = super::super::arpeggios::resolve_arpeggios(&input);
    assert!(arpeggios.contains(&Location(0, 0, 0, 0)));
    assert!(!arpeggios.contains(&Location(0, 0, 0, 1)));
}

#[test]
fn octave_and_pedal_spanners_cover_their_endpoint_notes() {
    let mut input = score(None, false, false);
    let page = &mut input.geometry[0];
    page.symbols.push(([0.0, 5.0, 4.0, 7.0], Some(0)));
    page.symbols.push(([0.0, 12.0, 4.0, 14.0], Some(0)));
    page.symbols.push(([0.0, 7.0, 1.0, 8.0], Some(0)));
    page.spanners.push((2, "octave_8a".into()));
    page.spanners.push((3, "pedal".into()));
    page.spanners.push((4, "repeatMark_segno".into()));
    let result = super::super::spanners::resolve_spanners(&input);
    let first = &result[&Location(0, 0, 0, 0)];
    let last = &result[&Location(0, 0, 0, 1)];
    assert_eq!(first.octave_shift, 1);
    assert_eq!(last.octave_shift, 1);
    assert!(first
        .before
        .iter()
        .any(|d| d.kind == "octave" && d.value == "down/8"));
    assert!(first
        .before
        .iter()
        .any(|d| d.kind == "pedal" && d.value == "start"));
    assert!(last
        .after
        .iter()
        .any(|d| d.kind == "octave" && d.value == "stop/8"));
    assert!(last
        .after
        .iter()
        .any(|d| d.kind == "pedal" && d.value == "stop"));
    let xml = crate::copisteria::write_musicxml_draft(&input).unwrap();
    assert!(xml.contains("<octave-shift type=\"down\" size=\"8\"/>"));
    assert!(xml.contains("<pedal type=\"start\" line=\"yes\"/>"));
    assert!(xml.contains("<segno />"));
    assert!(xml.contains("<octave>5</octave>"));
}

#[test]
#[ignore = "requires pinned ONNX models and generated arpeggio reference"]
fn arpeggios_match_reference_writer() {
    use crate::copisteria::PageRecognizer;
    use std::path::PathBuf;
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let root = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_ARPEGGIO_REFERENCE").unwrap());
    let reference: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("reference.json")).unwrap()).unwrap();
    let gray = std::fs::read(root.join("gray.bin")).unwrap();
    let mut recognizer = PageRecognizer::load(&models).unwrap();
    let page = recognizer
        .recognize_page(
            &gray,
            reference["width"].as_u64().unwrap() as usize,
            reference["height"].as_u64().unwrap() as usize,
        )
        .unwrap();
    let mut score = ScoreAssembly::default();
    score
        .append_page(
            &page.symbols,
            &page.staves,
            &page.systems,
            &page.readings,
            recognizer.metadata(),
        )
        .unwrap();
    let actual = super::super::arpeggios::resolve_arpeggios(&score);
    let expected = reference["writtenArpeggios"].as_array().unwrap();
    assert_eq!(actual.len(), expected.len(), "arpeggio note count");
    let mut used = vec![false; expected.len()];
    for loc in actual {
        let bounds = geometry(&score, loc).unwrap().2;
        let found = expected
            .iter()
            .enumerate()
            .position(|(i, item)| {
                !used[i]
                    && bounds
                        .iter()
                        .zip(item["box"].as_array().unwrap())
                        .all(|(a, b)| (a - b.as_f64().unwrap()).abs() < 0.16)
            })
            .unwrap_or_else(|| panic!("unmatched arpeggio {:?}", bounds));
        used[found] = true;
    }
}

#[test]
#[ignore = "requires pinned ONNX models and generated slur reference pages"]
fn real_page_slurs_match_reference() {
    use crate::copisteria::PageRecognizer;
    use std::path::PathBuf;
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let root = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_SLUR_REFERENCE").unwrap());
    let reference: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("reference.json")).unwrap()).unwrap();
    let gray = std::fs::read(root.join("gray.bin")).unwrap();
    let mut recognizer = PageRecognizer::load(&models).unwrap();
    let page = recognizer
        .recognize_page(
            &gray,
            reference["width"].as_u64().unwrap() as usize,
            reference["height"].as_u64().unwrap() as usize,
        )
        .unwrap();
    let mut score = ScoreAssembly::default();
    score
        .append_page(
            &page.symbols,
            &page.staves,
            &page.systems,
            &page.readings,
            recognizer.metadata(),
        )
        .unwrap();
    let ties = resolve_ties(&score);
    let slurs = super::super::slurs::resolve_slurs(&score, &ties).unwrap();
    let expected = reference["writtenSlurs"].as_array().unwrap();
    let actual_count: usize = slurs.values().map(Vec::len).sum();
    assert_eq!(actual_count, expected.len(), "slur endpoint count");
    let mut used = vec![false; expected.len()];
    for (loc, marks) in slurs {
        let bounds = geometry(&score, loc).unwrap().2;
        for (kind, number) in marks {
            let found = expected
                .iter()
                .enumerate()
                .position(|(i, item)| {
                    !used[i]
                        && item["type"] == kind
                        && bounds
                            .iter()
                            .zip(item["box"].as_array().unwrap())
                            .all(|(a, b)| (a - b.as_f64().unwrap()).abs() < 0.16)
                })
                .unwrap_or_else(|| panic!("unmatched slur {:?} {} {}", bounds, kind, number));
            used[found] = true;
        }
    }
}

#[test]
#[ignore = "requires pinned ONNX models and generated beam reference page"]
fn real_page_beams_match_reference() {
    use crate::copisteria::PageRecognizer;
    use std::path::PathBuf;
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let root = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_BEAM_REFERENCE").unwrap());
    let reference: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("reference.json")).unwrap()).unwrap();
    let gray = std::fs::read(root.join("gray.bin")).unwrap();
    let mut recognizer = PageRecognizer::load(&models).unwrap();
    let page = recognizer
        .recognize_page(
            &gray,
            reference["width"].as_u64().unwrap() as usize,
            reference["height"].as_u64().unwrap() as usize,
        )
        .unwrap();
    let mut score = ScoreAssembly::default();
    score
        .append_page(
            &page.symbols,
            &page.staves,
            &page.systems,
            &page.readings,
            recognizer.metadata(),
        )
        .unwrap();
    let beams = super::super::beams::resolve_beams(&score);
    let expected = reference["writtenBeams"].as_array().unwrap();
    assert_eq!(
        beams.values().map(|v| v.marks.len()).sum::<usize>(),
        expected.len(),
        "beam mark count"
    );
    let mut used = vec![false; expected.len()];
    for (loc, beam) in beams {
        let bounds = geometry(&score, loc).unwrap().2;
        for (number, value) in beam.marks {
            let found = expected
                .iter()
                .enumerate()
                .position(|(i, item)| {
                    !used[i]
                        && item["value"] == value
                        && item["number"] == number
                        && bounds
                            .iter()
                            .zip(item["box"].as_array().unwrap())
                            .all(|(a, b)| (a - b.as_f64().unwrap()).abs() < 0.16)
                })
                .unwrap_or_else(|| panic!("unmatched beam {:?} {} {}", bounds, number, value));
            used[found] = true;
        }
    }
}

#[test]
#[ignore = "requires pinned ONNX models and the Boogie reference page"]
fn real_page_ties_match_reference() {
    use crate::copisteria::PageRecognizer;
    use std::path::PathBuf;
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let base = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_FIXTURES").unwrap()).join("boogie");
    let reference: serde_json::Value =
        serde_json::from_slice(&std::fs::read(base.join("reference.json")).unwrap()).unwrap();
    assert_eq!(reference["ink"], false);
    let gray = std::fs::read(base.join("gray.bin")).unwrap();
    let mut recognizer = PageRecognizer::load(&models).unwrap();
    let page = recognizer
        .recognize_page(
            &gray,
            reference["width"].as_u64().unwrap() as usize,
            reference["height"].as_u64().unwrap() as usize,
        )
        .unwrap();
    assert!(!page.ink_layout);
    let mut score = ScoreAssembly::default();
    score
        .append_page(
            &page.symbols,
            &page.staves,
            &page.systems,
            &page.readings,
            recognizer.metadata(),
        )
        .unwrap();
    let first = score
        .parts
        .iter()
        .flat_map(|part| &part.measures)
        .flat_map(|measure| &measure.staves)
        .flatten()
        .next()
        .unwrap();
    assert_eq!(first.state.time, reference["openingMeter"], "opening meter");
    let actual = resolve_ties(&score);
    let expected = reference["writtenTies"].as_array().unwrap();
    assert_eq!(actual.len(), expected.len(), "tie endpoint count");
    let xml = crate::copisteria::write_musicxml_draft(&score).unwrap();
    let expected_starts = expected.iter().filter(|item| item["start"] == true).count();
    let expected_stops = expected.iter().filter(|item| item["stop"] == true).count();
    assert_eq!(
        xml.matches("<tie type=\"start\"/>").count(),
        expected_starts
    );
    assert_eq!(xml.matches("<tie type=\"stop\"/>").count(), expected_stops);
    let mut used = vec![false; expected.len()];
    for (loc, mark) in actual {
        let bounds = geometry(&score, loc).unwrap().2;
        let found = expected
            .iter()
            .enumerate()
            .position(|(i, item)| {
                !used[i]
                    && item["start"] == mark.start
                    && item["stop"] == mark.stop
                    && bounds
                        .iter()
                        .zip(item["box"].as_array().unwrap())
                        .all(|(a, b)| (a - b.as_f64().unwrap()).abs() < 0.16)
            })
            .unwrap_or_else(|| panic!("unmatched tie {:?} {:?}", bounds, mark));
        used[found] = true;
    }
}
