use super::common::*;

#[test]
fn cautionary_accidentals_keep_pitch_spelling() {
    for (alter, name) in [
        (-2, "flat-flat"),
        (-1, "flat"),
        (0, "natural"),
        (1, "sharp"),
        (2, "double-sharp"),
    ] {
        let mut n = note(3, [0, 1], 3, [1, 1], 0);
        n[4][0][2] = json!([alter, 1]);
        n[4][4] = json!(true);
        let data = xml([n], [1, 1]);
        let doc = Document::parse(&data).unwrap();
        assert_eq!(texts(doc.root(), "step"), ["F"]);
        assert_eq!(texts(doc.root(), "accidental"), [name]);
        assert_eq!(attrs(doc.root(), "accidental", "cautionary"), ["yes"]);
        assert_eq!(attrs(doc.root(), "accidental", "parentheses"), ["yes"]);
    }
}

#[test]
fn split_head_articulation_and_forced_accidental_apply_to_attack_only() {
    let mut n = note(3, [3, 4], 0, [1, 2], 1);
    n[4][3] = json!(true);
    n[4][5] = json!([["articulation-event", 0, "staccato", ""]]);
    let data = xml([n, note(3, [3, 4], 2, [1, 2], 1)], [5, 4]);
    let doc = Document::parse(&data).unwrap();
    let notes = nodes(doc.root(), "note");
    assert_eq!(notes.len(), 4);
    for tag in ["accidental", "staccato"] {
        assert_eq!(nodes(doc.root(), tag).len(), 1);
        assert_eq!(nodes(notes[0], tag).len(), 1);
    }
}

#[test]
fn shorter_tremolo_fragments_subtract_the_new_flags() {
    let data = xml(
        [
            note(3, [7, 8], 0, [3, 8], 1),
            event("tremolo-event", 3, [7, 8], json!([32])),
        ],
        [5, 4],
    );
    let doc = Document::parse(&data).unwrap();
    assert_eq!(texts(doc.root(), "type"), ["eighth", "quarter"]);
    assert_eq!(texts(doc.root(), "tremolo"), ["2", "3"]);
}

#[test]
fn respelling_a_middle_note_reconnects_both_beam_groups() {
    let mut rows = Vec::new();
    for (start, len, beam) in [
        (0, 1, "begin"),
        (1, 1, "continue"),
        (2, 2, "continue"),
        (4, 1, "continue"),
        (5, 1, "end"),
    ] {
        rows.push(note(3, [start, 8], 0, [len, 8], 3));
        rows.push(event("beam", 3, [start, 8], json!([[beam]])));
    }
    let data = xml(rows, [6, 8]);
    let doc = Document::parse(&data).unwrap();
    assert_eq!(texts(doc.root(), "beam"), ["begin", "end", "begin", "end"]);
    assert_eq!(
        texts(doc.root(), "type"),
        ["eighth", "eighth", "quarter", "eighth", "eighth"]
    );
}

#[test]
fn fractional_multiplier_needs_exact_time_modification_without_bracket() {
    let data = xml([note(3, [0, 1], 0, [1, 12], 3)], [1, 12]);
    let doc = Document::parse(&data).unwrap();
    assert_eq!(texts(doc.root(), "actual-notes"), ["3"]);
    assert_eq!(texts(doc.root(), "normal-notes"), ["2"]);
    assert!(nodes(doc.root(), "tuplet").is_empty());
}

#[test]
fn unknown_articulations_are_reported_with_their_source_anchor() {
    let input = stream(
        [
            note(3, [0, 1], 0, [1, 1], 0),
            event("articulation-event", 3, [0, 1], json!(["custom-art"])),
        ],
        [1, 1],
    );
    let result = convert("c'1", &input, ExportOptions::default()).unwrap();
    assert_eq!(result.warnings.len(), 1);
    assert!(result.warnings[0].contains("custom-art"));
    let doc = Document::parse(std::str::from_utf8(&result.musicxml).unwrap()).unwrap();
    assert_eq!(texts(doc.root(), "miscellaneous-field"), result.warnings);
    assert_eq!(texts(doc.root(), "step"), ["C"]);
}

#[test]
fn explicit_quarter_tones_keep_the_accidental_and_exact_pitch() {
    for (numerator, alter, name) in [
        (-3, "-1.5", "three-quarters-flat"),
        (-1, "-0.5", "quarter-flat"),
        (1, "0.5", "quarter-sharp"),
        (3, "1.5", "three-quarters-sharp"),
    ] {
        let mut n = note(3, [0, 1], 3, [1, 1], 0);
        n[4][0][2] = json!([numerator, 2]);
        n[4][3] = json!(true);
        let data = xml([n], [1, 1]);
        let doc = Document::parse(&data).unwrap();
        assert_eq!(texts(doc.root(), "alter"), [alter]);
        assert_eq!(texts(doc.root(), "accidental"), [name]);
    }
}

#[test]
fn rests_omit_stems_and_preserve_staff_position_and_mark_placement() {
    let data = xml(
        [
            event("clef", 2, [0, 1], json!(["clefs.G", -2, 0])),
            event("rest", 3, [0, 1], json!([[[1, 4], 2, 0]])),
            event("stem-direction", 3, [0, 1], json!([1])),
            event("rest-position", 3, [0, 1], json!([4])),
            event("rest", 3, [1, 4], json!([[[1, 4], 2, 0]])),
            event("rest-position", 3, [1, 4], json!([-4])),
            event("tuplet", 3, [1, 2], json!([2, 3, [1, 4], -1])),
            note(3, [1, 2], 0, [1, 12], 3),
            event("slur-event", 3, [1, 2], json!([-1, "", -1])),
            event("articulation-event", 3, [1, 2], json!(["staccato", -1])),
            note(3, [7, 12], 1, [1, 12], 3),
            note(3, [2, 3], 2, [1, 12], 3),
            event("slur-event", 3, [2, 3], json!([1, "", -1])),
            event("tuplet-end", 3, [3, 4], json!([])),
            event("clef", 2, [3, 4], json!(["clefs.F_change", 2, 0])),
            event("rest", 3, [3, 4], json!([[[1, 4], 2, 0]])),
            event("rest-position", 3, [3, 4], json!([4])),
        ],
        [1, 1],
    );
    let doc = Document::parse(&data).unwrap();
    let root = doc.root();
    assert!(nodes(root, "stem").is_empty());
    assert_eq!(texts(root, "display-step"), ["F", "E", "A"]);
    assert_eq!(texts(root, "display-octave"), ["5", "4", "3"]);
    assert_eq!(nodes(root, "slur")[0].attribute("placement"), Some("below"));
    assert_eq!(nodes(root, "slur")[1].attribute("placement"), None);
    assert_eq!(
        nodes(root, "tuplet")[0].attribute("placement"),
        Some("below")
    );
    assert_eq!(
        nodes(root, "staccato")[0].attribute("placement"),
        Some("below")
    );
}

#[test]
fn scaled_and_tuplet_skips_materialize_as_hidden_rests_and_complete_tuplets() {
    let data = xml(
        [
            // Beat 1: unbracketed scaled triplet with middle skip (e'8*2/3 s8*2/3 a8*2/3)
            note(3, [0, 1], 2, [1, 12], 3),
            event("skip", 3, [1, 12], json!([[[1, 12], 3, 0]])),
            note(3, [1, 6], 0, [1, 12], 3),
            // Beat 2: incomplete explicit 3:2 tuplet followed by trailing scaled skip
            event("tuplet", 3, [1, 4], json!([2, 3, [1, 6], -1])),
            note(3, [1, 4], 3, [1, 12], 3),
            note(3, [1, 3], 4, [1, 12], 3),
            event("tuplet-end", 3, [5, 12], json!([])),
            event("skip", 3, [5, 12], json!([[[1, 12], 3, 0]])),
            // Beats 3-4: normal dyadic half skip stays a <forward>
            event("skip", 3, [1, 2], json!([[[1, 2], 1, 0]])),
        ],
        [1, 1],
    );
    let doc = Document::parse(&data).unwrap();
    let root = doc.root();
    let notes = nodes(root, "note");
    assert_eq!(notes.len(), 6);
    assert_eq!(notes[1].attribute("print-object"), Some("no"));
    assert_eq!(notes[5].attribute("print-object"), Some("no"));
    assert_eq!(texts(root, "actual-notes"), ["3"; 6]);
    assert_eq!(texts(root, "normal-notes"), ["2"; 6]);
    // Beat 1 gets an implicit hidden tuplet (bracket="no", show-number="none")
    // and Beat 2's explicit tuplet stop moves from notes[4] to notes[5].
    let tuplet_starts: Vec<_> = notes
        .iter()
        .enumerate()
        .filter_map(|(i, n)| {
            n.descendants()
                .find(|d| d.has_tag_name("tuplet") && d.attribute("type") == Some("start"))
                .map(|d| (i, d.attribute("bracket"), d.attribute("show-number")))
        })
        .collect();
    assert_eq!(
        tuplet_starts,
        [(0, Some("no"), Some("none")), (3, None, None)]
    );
    let tuplet_stops: Vec<_> = notes
        .iter()
        .enumerate()
        .filter(|(_, n)| {
            n.descendants()
                .any(|d| d.has_tag_name("tuplet") && d.attribute("type") == Some("stop"))
        })
        .map(|(i, _)| i)
        .collect();
    assert_eq!(tuplet_stops, [2, 5]);
    // Only the normal dyadic half skip at beats 3-4 remains a <forward>.
    assert_eq!(nodes(root, "forward").len(), 1);
}
