//! MusicXML contracts for a reviewed subset of LilyPond's input/regression.
//! Each test reads the unmodified file corresponding to its name.
use ossia_engine::{DocumentId, Engine, ErrorCode, RunContext, SourceSnapshot};
use roxmltree::{Document, Node};
use std::{env, fs, path::PathBuf};

#[path = "native_musicxml/checks.rs"]
mod checks;

fn export(label: &str, work: &std::path::Path) -> Result<Vec<u8>, ossia_types::AppError> {
    let inputs = PathBuf::from(env::var_os("OSSIA_LILYPOND_REGRESSION").unwrap());
    let source = fs::read(inputs.join(format!("{label}.ly"))).unwrap();
    let snapshot = SourceSnapshot::new(DocumentId::new(), source).unwrap();
    let root = PathBuf::from(env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let context = RunContext::default();
    let engine = Engine::verify(&root, work, &context).unwrap();
    engine.export_musicxml(&snapshot, &context)
}

fn run(case: &str, inspect: impl FnOnce(Node<'_, '_>)) {
    check_score(case, None, inspect);
}

fn check_score(case: &str, expected_warning: Option<&str>, inspect: impl FnOnce(Node<'_, '_>)) {
    let label = case.trim_start_matches("r#").replace('_', "-");
    let work = tempfile::tempdir().unwrap();
    let bytes = export(&label, work.path()).unwrap();
    checks::validate_schema(&bytes, work.path(), &label);
    let doc = Document::parse(std::str::from_utf8(&bytes).unwrap()).unwrap();
    let root = doc.root_element();
    assert_eq!(root.attribute("version"), Some("4.0"));
    assert!(!nodes(root, "note").is_empty());
    checks::validate_measure_timing(root, &label);
    inspect(root);
    let warnings: Vec<_> = nodes(root, "miscellaneous-field")
        .into_iter()
        .filter(|n| n.attribute("name") == Some("ossia:export-warning"))
        .collect();
    match expected_warning {
        None => assert!(warnings.is_empty(), "{warnings:?}"),
        Some(kind) => {
            assert!(!warnings.is_empty(), "expected {kind} diagnostic");
            for warning in warnings {
                assert!(warning.text().unwrap().contains(kind), "{warning:?}");
            }
        }
    }
}

fn nodes<'a, 'b>(root: Node<'a, 'b>, tag: &str) -> Vec<Node<'a, 'b>> {
    root.descendants().filter(|n| n.has_tag_name(tag)).collect()
}

fn texts<'a>(root: Node<'a, '_>, tag: &str) -> Vec<&'a str> {
    nodes(root, tag)
        .into_iter()
        .map(|n| n.text().unwrap())
        .collect()
}

fn attrs<'a>(root: Node<'a, '_>, tag: &str, attr: &str) -> Vec<&'a str> {
    nodes(root, tag)
        .into_iter()
        .map(|n| n.attribute(attr).unwrap())
        .collect()
}

macro_rules! case {
    ($name:ident, $check:expr) => {
        #[test]
        #[ignore = "run pnpm verify:musicxml --official"]
        fn $name() { run(stringify!($name), $check); }
    };
    ($name:ident, $($tag:literal => $count:literal),+) => {
        case!($name, |root| {
            $(assert_eq!(nodes(root, $tag).len(), $count, "{}", $tag);)+
        });
    };
}

case!(accidental_cautionary, |r| {
    assert_eq!(attrs(r, "accidental", "cautionary"), ["yes"; 3]);
});
case!(accidental_double, |r| {
    assert_eq!(texts(r, "accidental"), ["sharp"; 2]);
    assert_eq!(texts(r, "fifths"), ["1"]);
});
case!(accidental_forced_tie, "accidental" => 4, "tie" => 8, "tied" => 8);
case!(accidental_quarter, |r| {
    assert_eq!(texts(r, "step"), ["C"; 10]);
    assert_eq!(
        texts(r, "alter"),
        ["-2", "-1.5", "-1", "-0.5", "0.5", "1", "1.5", "2"]
    );
});
case!(arpeggio, |r| {
    let marks = nodes(r, "arpeggiate");
    assert_eq!(marks.len(), 18);
    for direction in ["up", "down"] {
        assert_eq!(
            marks
                .iter()
                .filter(|n| n.attribute("direction") == Some(direction))
                .count(),
            6
        );
    }
});
case!(articulation_snappizzicato, "snap-pizzicato" => 1);
case!(breathing_sign_accidentals, "breath-mark" => 6, "chord" => 6);
case!(chord_repetition, "chord" => 12, "slur" => 4, "staccatissimo" => 2, "fingering" => 3);
case!(chord_repetition_accidentals, "chord" => 24, "accidental" => 4);
case!(chord_repetition_relative, |r| {
    let bars = nodes(r, "measure");
    assert_eq!(bars.len(), 2);
    for tag in ["step", "octave"] {
        assert_eq!(texts(bars[0], tag), texts(bars[1], tag));
    }
});
case!(chord_repetition_times, "tie" => 6, "time-modification" => 18, "tuplet" => 4);
case!(clef_ottava, |r| {
    assert_eq!(
        attrs(r, "octave-shift", "size"),
        ["8", "8", "15", "15", "8", "8"]
    );
});
case!(fermata_rest_position, |r| {
    let notes = nodes(r, "note");
    assert_eq!(notes.len(), 2);
    for note in notes {
        assert_eq!(texts(note, "fermata"), ["normal"]);
    }
});
case!(fingering, |r| {
    assert_eq!(texts(r, "fingering"), ["4", "1", "4", "1", "2", "3", "4"]);
});
case!(glissando_chord, "glissando" => 28);
case!(glissando_consecutive, |r| {
    assert_eq!(
        attrs(r, "glissando", "type"),
        ["start", "stop", "start", "stop"]
    );
});
case!(glissando_skip, |r| {
    let notes = nodes(r, "note");
    assert_eq!(attrs(notes[0], "glissando", "type"), ["start"]);
    assert!(nodes(notes[1], "glissando").is_empty());
    assert_eq!(attrs(notes[2], "glissando", "type"), ["stop"]);
});
case!(grace_partial, |r| {
    let first = nodes(r, "measure")[0];
    assert_eq!(first.attribute("implicit"), Some("yes"));
    assert_eq!(nodes(first, "grace").len(), 1);
});
case!(grace_slashed_no_slur, "grace" => 1, "tie" => 2, "slur" => 0);
case!(grace_types, |r| {
    assert_eq!(attrs(r, "grace", "slash"), ["no", "no", "yes"]);
    assert_eq!(nodes(r, "slur").len(), 4);
});
case!(key_signature_cancellation, |r| {
    assert_eq!(texts(r, "fifths"), ["3", "-4", "7", "0"]);
});
case!(ottava_consecutive, |r| {
    assert_eq!(
        attrs(r, "octave-shift", "type"),
        ["down", "stop", "up", "stop"]
    );
});
case!(partial_in_mid_piece, |r| {
    let bar = nodes(r, "measure")[1];
    assert_eq!(bar.attribute("implicit"), Some("yes"));
    assert_eq!(texts(bar, "type"), ["eighth"; 2]);
    assert_eq!(texts(bar, "beam"), ["begin", "end"]);
});
case!(pedal_end, |r| {
    assert_eq!(attrs(r, "pedal", "type"), ["start"]);
});
case!(pedal_ped, |r| {
    assert_eq!(attrs(r, "pedal", "type"), ["start", "stop"].repeat(5));
});
case!(phrasing_slur_tuplet, "slur" => 2, "tuplet" => 2);
case!(rehearsal_mark_end_of_score, |r| {
    assert_eq!(texts(r, "rehearsal"), ["A"]);
    assert_eq!(texts(r, "offset"), texts(r, "duration"));
});
case!(rehearsal_mark_final_score, |r| {
    assert_eq!(texts(r, "rehearsal"), ["Final Mark"]);
    assert_eq!(texts(r, "offset"), texts(r, "duration"));
});
case!(rehearsal_mark_letter, |r| {
    assert_eq!(
        texts(r, "rehearsal"),
        ["A", "G", "H", "J", "Y", "Z", "AA", "AB", "AC"]
    );
});
case!(rehearsal_mark_number, |r| {
    assert_eq!(nodes(r, "coda").len(), 1);
    assert_eq!(texts(r, "rehearsal"), ["1", "[2]", "(3)", "(4)"]);
});
case!(tie_chord_partial, "tie" => 4, "tied" => 4, "chord" => 6);
case!(tie_grace, "grace" => 2, "tie" => 4, "tied" => 4);
case!(tie_whole, "tie" => 12, "tied" => 12);

// This fixture compares two complete scores. Never silently choose one.
#[test]
#[ignore = "run pnpm verify:musicxml --official"]
fn time_signature_midmeasure() {
    let work = tempfile::tempdir().unwrap();
    let error = export("time-signature-midmeasure", work.path()).unwrap_err();
    assert_eq!(error.code, ErrorCode::UnsupportedSource);
    assert!(error.message.contains("one unambiguous layout score"));
}

case!(trill_spanner, |r| {
    assert_eq!(attrs(r, "wavy-line", "type"), ["start", "stop"]);
});
case!(trill_spanner_auto_stop, |r| {
    assert_eq!(nodes(r, "trill-mark").len(), 2);
    assert_eq!(
        attrs(r, "wavy-line", "type"),
        ["start", "stop", "start", "stop"]
    );
});
case!(trill_spanner_chained, |r| {
    assert_eq!(nodes(r, "trill-mark").len(), 5);
    assert_eq!(attrs(r, "wavy-line", "type"), ["start", "stop"].repeat(5));
});
case!(trill_spanner_terminated_implicitly, |r| {
    assert_eq!(nodes(r, "trill-mark").len(), 1);
    assert_eq!(attrs(r, "wavy-line", "type"), ["start", "stop"]);
});
case!(tuplet_beam, "tuplet" => 6, "time-modification" => 10, "beam" => 11);
case!(tuplet_rest, "tuplet" => 16, "time-modification" => 24, "rest" => 11);
case!(tuplet_single_note, "tuplet" => 6, "tremolo" => 3);
case!(tuplet_nest_beam, |r| {
    assert_eq!(
        texts(r, "actual-notes"),
        [&["35"; 5][..], &["7"; 3]].concat()
    );
    assert_eq!(
        texts(r, "normal-notes"),
        [&["16"; 5][..], &["4"; 3]].concat()
    );
});

// Keep each upstream filename individually filterable in the Rust harness.
macro_rules! fixture {
    (@warning) => { None };
    (@warning $warning:literal) => { Some($warning) };
    ($name:ident, $parts:literal, $bars:literal, $notes:literal $(, $tag:literal)* $(, warning = $warning:literal)?) => {
        #[test]
        #[ignore = "run pnpm verify:musicxml --official"]
        #[allow(non_snake_case)]
        fn $name() {
            check_structure(stringify!($name), [$parts,$bars,$notes], &[$($tag),*], fixture!(@warning $($warning)?));
        }
    }
}

fn check_structure(case: &str, counts: [usize; 3], tags: &[&str], warning: Option<&str>) {
    check_score(case, warning, |root| {
        for (tag, count) in ["part", "measure", "note"].into_iter().zip(counts) {
            assert_eq!(nodes(root, tag).len(), count, "{case}: {tag}");
        }
        for tag in tags {
            assert!(
                root.descendants().any(|n| n.has_tag_name(*tag)),
                "{case}: missing {tag}"
            );
        }
    });
}

#[path = "lilypond_regression/catalog.rs"]
mod catalog;

case!(laissez_vibrer_chords, |r| {
    assert_eq!(attrs(r, "tied", "type"), ["let-ring"; 3]);
    assert!(nodes(r, "tie").is_empty());
    assert!(nodes(nodes(r, "note")[1], "tied").is_empty());
});
case!(repeat_tie_chords, |r| {
    assert_eq!(attrs(r, "tied", "type"), ["stop", "start"].repeat(5));
    assert!(nodes(r, "tie").is_empty());
    assert!(nodes(nodes(r, "note")[1], "tied").is_empty());
});
case!(compound_time_signature_style, |r| {
    let times = nodes(r, "time");
    assert_eq!(texts(times[2], "beats"), ["1", "2"]);
    assert_eq!(texts(times[2], "beat-type"), ["1", "2"]);
    assert_eq!(texts(times[4], "beats"), ["4", "3+3+2"]);
    assert_eq!(texts(times[4], "beat-type"), ["4", "8"]);
});
case!(drums, |r| {
    assert_eq!(texts(r, "staff-lines"), ["2"]);
    assert_eq!(nodes(r, "part").len(), 2);
    assert!(!nodes(r, "unpitched").is_empty());
});

case!(finger_glide_spanner_multiple_fingerings, |r| {
    assert_eq!(texts(r, "fingering"), ["1", "3", "1", "3"]);
});

// Guard explicit feature boundaries separately from successful exports.
// A compiler crash or a different rejection is a regression.
mod unsupported {
    use super::*;
    fn check(case: &str, feature: &str) {
        let work = tempfile::tempdir().unwrap();
        let error = export(&case.replace('_', "-"), work.path()).unwrap_err();
        assert_eq!(error.code, ErrorCode::UnsupportedSource, "{error:?}");
        assert!(error.message.contains(feature), "{error:?}");
    }
    macro_rules! unsupported {
        ($feature:literal, $($name:ident),+ $(,)?) => {$(
            #[test]
            #[ignore = "run pnpm verify:musicxml --official"]
            #[allow(non_snake_case)]
            fn $name(){check(stringify!($name),$feature);}
        )+};
    }
    include!("lilypond_regression/unsupported.rs");
}

case!(metronome_range, |r| {
    assert_eq!(texts(r, "per-minute"), ["66–72", "124–132"]);
    // The second printed mark is a standalone event, with no tempo change.
    assert_eq!(attrs(r, "sound", "tempo"), ["69", "69"]);
});
case!(metronome_marking_fractional, |r| {
    assert_eq!(
        texts(r, "per-minute"),
        ["0.25", "49.75", "0.25–49.75", "75–100"]
    );
    let tempos = attrs(r, "sound", "tempo");
    for (value, expected) in tempos.iter().zip([1.0 / 3.0, 49.8, 376.0 / 15.0, 87.6]) {
        assert!((value.parse::<f64>().unwrap() - expected).abs() < 1e-8);
    }
    assert_eq!(tempos.len(), 4);
});
