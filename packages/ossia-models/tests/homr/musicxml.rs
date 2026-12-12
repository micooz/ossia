use super::*;

#[test]
fn initial_clef_shares_attributes_with_divisions() {
    let voice = vec![
        Symbol::new("clef_G2"),
        Symbol::new("rest_4"),
        Symbol::new("clef_F4"),
        Symbol::new("rest_4"),
    ];
    let xml = generate_xml(&[voice], "").unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let measure = doc
        .descendants()
        .find(|n| n.has_tag_name("measure"))
        .unwrap();
    let attrs: Vec<_> = measure
        .children()
        .filter(|n| n.has_tag_name("attributes"))
        .collect();
    assert_eq!(attrs.len(), 2);
    assert!(attrs[0].children().any(|n| n.has_tag_name("divisions")));
    assert!(attrs[0].children().any(|n| n.has_tag_name("clef")));
    assert!(attrs[1].children().any(|n| n.has_tag_name("clef")));
}

fn pitched(rhythm: &str, pitch: &str, position: &str) -> Symbol {
    let mut note = Symbol::new(rhythm);
    note.pitch = pitch.into();
    note.position = position.into();
    note
}

fn sustained_bar(second: &str, last: &str) -> Vec<Symbol> {
    vec![
        Symbol::new("timeSignature/4"),
        pitched("note_2.", "E3", "upper2"),
        Symbol::new("chord"),
        pitched("note_4", "A4", "upper"),
        pitched("note_4", "B4", "upper"),
        Symbol::new("chord"),
        pitched(second, "D4", "upper2"),
        pitched(last, "C5", "upper"),
        Symbol::new("barline"),
        pitched("note_2.", "C5", "upper"),
        Symbol::new("barline"),
        pitched("note_2.", "E5", "upper"),
        Symbol::new("barline"),
    ]
}

#[test]
fn sustained_note_does_not_delay_a_complete_parallel_line() {
    let xml = generate_xml(&[sustained_bar("note_4", "note_4")], "").unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let bar = doc
        .descendants()
        .find(|n| n.has_tag_name("measure"))
        .unwrap();
    let (mut cursor, mut onset) = (0, 0);
    let mut notes = Vec::new();
    for el in bar.children().filter(|e| e.is_element()) {
        let field = |tag: &str| {
            el.children()
                .find(|n| n.has_tag_name(tag))
                .and_then(|n| n.text())
        };
        let Some(value) = field("duration") else {
            continue;
        };
        let duration = value.parse::<i32>().unwrap();
        match el.tag_name().name() {
            "backup" => cursor -= duration,
            "forward" => cursor += duration,
            "note" => {
                if !el.children().any(|n| n.has_tag_name("chord")) {
                    onset = cursor;
                    cursor += duration;
                }
                notes.push((field("voice").unwrap(), onset, duration));
            }
            _ => unreachable!(),
        }
    }
    notes.sort();
    assert_eq!(
        notes,
        [
            ("1", 0, 1),
            ("1", 1, 1),
            ("1", 1, 1),
            ("1", 2, 1),
            ("2", 0, 3)
        ]
    );
}

#[test]
fn unequal_chord_durations_or_an_incomplete_line_keep_the_voice_wait() {
    for (second, last) in [("note_2", "note_4"), ("note_4", "note_8")] {
        let xml = generate_xml(&[sustained_bar(second, last)], "").unwrap();
        assert!(xml.contains("<forward>"));
    }
}

#[test]
fn distinct_unison_voices_are_not_merged_into_a_duplicate_chord() {
    let mut voice = sustained_bar("note_4", "note_4");
    voice[6].pitch = "B4".into();
    let xml = generate_xml(&[voice], "").unwrap();
    assert!(xml.contains("<forward>"));
}
