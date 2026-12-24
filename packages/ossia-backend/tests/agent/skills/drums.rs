use super::*;
use crate::{DrumSound, InputFormat, Runtime, SampleInstrument, DEFAULT_AUTHOR};
use ossia_engine::{Engine, RunContext};
use ossia_library::{ImportRequest, Library};
use std::sync::Arc;

fn examples(skill: &str) -> Vec<&str> {
    skill
        .split("```lilypond\n")
        .skip(1)
        .map(|block| block.split_once("```").unwrap().0)
        .collect()
}

#[test]
fn drum_examples_are_available_in_both_languages() {
    let home = tempfile::tempdir().unwrap();
    let skill = agent_read(home.path(), "arrange-drums").unwrap();
    let english = examples(&skill.content);
    let chinese = BUILTIN_SKILLS
        .get_file("arrange-drums/SKILL.zh-CN.md")
        .unwrap()
        .contents_utf8()
        .unwrap();
    assert_eq!(english.len(), 6);
    assert_eq!(english, examples(chinese));
    assert_eq!(
        parse(&skill.content).unwrap().description,
        skill.skill.description
    );
}

#[test]
fn duet_distinguishes_unpitched_hits_from_piano_notes_on_the_same_key() {
    let home = tempfile::tempdir().unwrap();
    let skill = agent_read(home.path(), "arrange-drums").unwrap();
    let english = examples(&skill.content);
    let duet = ossia_score::analyze_source(english.last().unwrap());
    let events = &duet.events;
    assert!(events
        .iter()
        .any(|event| event.pitches == [36] && event.unpitched.is_none()));
    assert!(events.iter().any(|event| event.pitches == [36]
        && event.unpitched.as_deref() == Some(&[DrumSound::Kick.into()])));
    // The chord <hh sn> keeps written order even though MIDI keys are sorted.
    assert!(events.iter().any(|event| event.pitches == [38, 42]
        && event.unpitched.as_deref()
            == Some(&[DrumSound::HiHat.into(), DrumSound::Snare.into()])));
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_drum_examples_and_starter_import_with_playback() {
    let home = tempfile::tempdir().unwrap();
    let context = RunContext::default();
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let engine = Arc::new(Engine::verify(&root, &home.path().join("scratch"), &context).unwrap());
    let library = Library::open(&home.path().join("library")).unwrap();
    let runtime = Runtime::new(library, engine.clone(), "http://127.0.0.1:3211".into());
    let skill = agent_read(home.path(), "arrange-drums").unwrap();
    let mut sources = examples(&skill.content);
    sources.push(include_str!("../../../resources/starter/drums-rock-13.ly"));
    let cases = [
        ("Rock", 1, 12, 0),
        ("Funk", 1, 20, 0),
        ("Shuffle", 1, 14, 0),
        ("6/8", 1, 9, 0),
        ("Fill", 2, 25, 0),
        ("Piano and drums", 1, 12, 8),
        ("Rock Groove No. 13", 16, 217, 0),
    ];
    assert_eq!(sources.len(), cases.len());
    for (source, (title, bars, hits, pitched)) in sources.into_iter().zip(cases) {
        let outcome = runtime
            .library
            .import(
                engine.as_ref(),
                ImportRequest {
                    title,
                    input: source.as_bytes(),
                    format: InputFormat::Ly,
                    confirmation: None,
                    author: DEFAULT_AUTHOR,
                },
                &context,
            )
            .unwrap();
        assert_eq!(
            outcome.report.measures,
            Some(bars),
            "{title}: {:?}",
            outcome.report.measure_count_reason
        );
        let doc = outcome
            .document
            .unwrap_or_else(|| panic!("{title}: {:?}", outcome.report));
        let render = runtime.context(doc.document_id).unwrap().render.unwrap();
        assert_eq!(render.manifest.pages.len(), 1, "{title}");
        let playback = runtime.playback(&render.render_key).unwrap();
        assert_eq!(playback.notes.len(), hits + pitched, "{title}");
        let mapped = playback
            .groups
            .iter()
            .filter(|group| group.start_seconds.is_some() && !group.element_ids.is_empty())
            .map(|group| group.pitches.len())
            .sum::<usize>();
        assert_eq!(mapped, hits + pitched, "{title}: mapped hits and notes");
        let drums = playback
            .notes
            .iter()
            .filter(|note| note.unpitched.is_some())
            .collect::<Vec<_>>();
        assert_eq!(drums.len(), hits, "{title}");
        for note in &drums {
            assert_eq!(note.instrument, SampleInstrument::Drums, "{title}");
            let sound = note.unpitched.as_ref().expect("missing kit sound");
            let drum = DrumSound::from_lily(&sound.id).unwrap();
            assert_eq!(drum.midi(), note.pitch, "{title}");
            assert_eq!(sound.name, drum.name(), "{title}");
            assert_eq!(sound.name_zh.as_deref(), Some(drum.name_zh()), "{title}");
            assert!(
                note.velocity.is_some_and(|velocity| velocity > 0),
                "{title}"
            );
        }
        if matches!(title, "Rock" | "Piano and drums") {
            // The same groove should survive the addition of a piano playing MIDI key 36.
            let mut keys = drums.iter().map(|note| note.pitch).collect::<Vec<_>>();
            keys.sort_unstable();
            assert_eq!(
                keys,
                [36, 36, 38, 38, 42, 42, 42, 42, 42, 42, 42, 42],
                "{title}"
            );
        }
        if pitched > 0 {
            assert!(
                playback
                    .notes
                    .iter()
                    .any(|note| note.instrument == SampleInstrument::Piano
                        && note.pitch == 36
                        && note.unpitched.is_none()),
                "{title}"
            );
        }
    }
}
