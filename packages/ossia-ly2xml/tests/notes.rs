use super::common::*;

#[test]
fn lyrics_follow_voice_and_keep_the_last_syllable() {
    let mut rows = quarters();
    rows.extend([
        json!(["context", 4, 1, "Lyrics", ""]),
        event("lyric-event", 4, [0, 1], json!([3, "你好 & <世界>"])),
        event("hyphen-event", 4, [0, 1], json!([3, ""])),
        event("extender-event", 4, [0, 1], json!([3, ""])),
        event("lyric-event", 4, [3, 4], json!([3, "末"])),
    ]);
    let data = xml(rows, [1, 1]);
    let doc = Document::parse(&data).unwrap();
    assert_eq!(texts(doc.root(), "text"), ["你好 & <世界>", "末"]);
    assert_eq!(texts(doc.root(), "syllabic"), ["begin", "end"]);
    assert_eq!(
        attrs(doc.root(), "extend", "type"),
        ["start", "continue", "stop"]
    );
}

#[test]
fn reject_ambiguous_or_floating_lyrics() {
    let lyrics = json!(["context", 4, 1, "Lyrics", ""]);
    let lyric = event("lyric-event", 4, [0, 1], json!([3, "la"]));
    rejected(
        [lyrics.clone(), lyric.clone(), lyric.clone()],
        "multiple syllables",
    );
    rejected(
        [
            lyrics.clone(),
            lyric.clone(),
            event("lyric-event", 4, [1, 4], json!([5, "la"])),
        ],
        "identifiable melody",
    );
    rejected(
        [lyrics, lyric, note(3, [1, 4], 0, [1, 4], 2)],
        "matching note",
    );
}

#[test]
fn split_triplet_keeps_bracket_and_exact_ratio() {
    let mut rows = vec![event("tuplet", 3, [7, 8], json!([2, 3, [1, 4]]))];
    for i in 0..3 {
        rows.push(note(3, [21 + i * 2, 24], i as u8, [1, 12], 3));
    }
    rows.push(event("tuplet-end", 3, [9, 8], json!([])));
    let data = xml(rows, [9, 8]);
    let doc = Document::parse(&data).unwrap();
    assert_eq!(attrs(doc.root(), "tuplet", "type"), ["start", "stop"]);
    assert_eq!(texts(doc.root(), "actual-notes"), ["3"; 4]);
    assert_eq!(texts(doc.root(), "normal-notes"), ["2"; 4]);
    assert_eq!(texts(doc.root(), "duration"), ["21", "2", "1", "1", "2"]);
    assert_eq!(texts(doc.root(), "step"), ["C", "D", "D", "E"]);
}

#[test]
fn invalid_ties_are_fatal_even_with_slur_recovery() {
    for kind in ["tied-head", "tied-stop"] {
        let rows = [
            note(3, [0, 1], 0, [1, 4], 2),
            event(kind, 3, [0, 1], json!([[0, 4, [0, 1]]])),
        ];
        let err = convert(
            "",
            &stream(rows, [1, 4]),
            ExportOptions {
                omit_unpaired_slurs: true,
            },
        )
        .unwrap_err();
        assert!(err.message.contains("non-adjacent tie"));
    }
}

#[test]
fn reject_overlaps_within_one_voice_and_nonpositive_notes() {
    rejected(
        [note(3, [0, 1], 0, [1, 2], 1), note(3, [1, 4], 1, [1, 4], 2)],
        "overlapping durations",
    );
    rejected(
        [note(3, [0, 1], 0, [1, 2], 1), note(3, [0, 1], 1, [1, 4], 2)],
        "overlapping notes",
    );
    rejected([note(3, [0, 1], 0, [0, 1], 2)], "nonpositive");
}

#[test]
fn detached_dynamics_do_not_reclassify_unrelated_lyrics() {
    let lyrics = json!(["context", 4, 1, "Lyrics", ""]);
    rejected(
        [
            lyrics.clone(),
            event("lyric-event", 4, [0, 1], json!([0, "p"])),
        ],
        "identifiable melody",
    );
    rejected(
        [
            lyrics.clone(),
            event("dynamic", 4, [0, 1], json!(["mp", true])),
            event("lyric-event", 4, [1, 4], json!([3, "la"])),
        ],
        "mixed lyrics",
    );
    rejected(
        [
            lyrics,
            json!(["context", 5, 1, "Staff", ""]),
            event("dynamic", 4, [0, 1], json!(["mp", true])),
        ],
        "identifiable part",
    );
}
