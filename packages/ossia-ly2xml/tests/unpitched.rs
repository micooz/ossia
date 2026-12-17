use super::events::{Duration, Fraction, Sound};
use super::measures::Measure;
use super::notes::{Head, Note, Voice};
use super::score::{Part, Score, Staff};
use super::unpitched::Unpitched;
use super::write;
use ossia_types::UnpitchedSound;
use roxmltree::Document;

fn anvil_score(midi: Option<(u8, u8)>) -> Score {
    let anvil = Unpitched {
        instrument: UnpitchedSound {
            id: "anvil".into(),
            name: "Anvil".into(),
            name_zh: None,
        },
        midi,
        position: 0,
        notehead: "diamond",
        technique: None,
    };
    let damped = Unpitched {
        notehead: "x",
        technique: Some(("stopped", "above")),
        ..anvil.clone()
    };
    let mut voice = Voice::default();
    for (time, sound) in [(0, anvil), (1, damped)] {
        let mut note = Note::new(1, Duration(Fraction(1, 4), 2, 0), false);
        note.heads.push(Head {
            sound: Sound::Unpitched(Box::new(sound)),
            parenthesized: false,
            tab: None,
            force: false,
            cautionary: false,
            tie_start: false,
            tie_stop: false,
            articulations: vec![],
        });
        voice.notes.insert(time, note);
    }
    Score {
        layout: Default::default(),
        metadata: Default::default(),
        warnings: vec![],
        meters: [(0, vec![(vec![2], 4)])].into(),
        lead_in_ms: 0,
        divisions: 1,
        measures: vec![Measure {
            from: 0,
            to: 2,
            number: 1,
            fragment: 0,
            implicit: false,
            left: Default::default(),
            right: Default::default(),
        }],
        parts: vec![Part {
            name: "Percussion".into(),
            midi_program: None,
            staves: vec![Staff {
                clefs: [(0, ("clefs.percussion".into(), 0, 0))].into(),
                voices: vec![voice],
                ..Default::default()
            }],
            harmonies: Default::default(),
        }],
        tempo: Default::default(),
    }
}

#[test]
fn unmapped_anvil_keeps_one_instrument_across_notation_changes() {
    let xml = write::encode(&anvil_score(None), &|| Ok(())).unwrap();
    let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    let elements = |tag: &'static str| doc.descendants().filter(move |n| n.has_tag_name(tag));
    let instruments: Vec<_> = elements("score-instrument").collect();
    assert_eq!(instruments.len(), 1);
    assert_eq!(
        elements("instrument-name").next().unwrap().text(),
        Some("Anvil")
    );
    let id = instruments[0].attribute("id").unwrap();
    assert_eq!(
        elements("instrument")
            .map(|n| n.attribute("id"))
            .collect::<Vec<_>>(),
        [Some(id), Some(id)]
    );
    for tag in ["pitch", "midi-instrument", "midi-channel", "midi-unpitched"] {
        assert_eq!(elements(tag).count(), 0, "unexpected {tag}");
    }
    assert_eq!(elements("unpitched").count(), 2);
    assert_eq!(elements("display-step").next().unwrap().text(), Some("B"));
    assert_eq!(elements("display-octave").next().unwrap().text(), Some("4"));
    assert_eq!(
        elements("notehead")
            .filter_map(|n| n.text())
            .collect::<Vec<_>>(),
        ["diamond", "x"]
    );
    assert_eq!(
        elements("stopped").next().unwrap().attribute("placement"),
        Some("above")
    );
}

#[test]
fn explicit_mapping_keeps_the_supplied_channel_and_key() {
    let xml = write::encode(&anvil_score(Some((2, 127))), &|| Ok(())).unwrap();
    let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    let mut mappings = doc
        .descendants()
        .filter(|n| n.has_tag_name("midi-instrument"));
    let mapping = mappings.next().unwrap();
    assert!(mappings.next().is_none());
    let value = |tag: &'static str| {
        mapping
            .children()
            .find(|n| n.has_tag_name(tag))
            .unwrap()
            .text()
            .unwrap()
    };
    assert_eq!(value("midi-channel"), "3");
    assert_eq!(value("midi-unpitched"), "128");
}
