use super::*;
use crate::{InputFormat, Runtime, SampleInstrument, DEFAULT_AUTHOR};
use ossia_engine::{Engine, RunContext};
use ossia_library::{ImportRequest, Library};
use std::sync::Arc;

const CHINESE_ENSEMBLE_STARTER: &str = include_str!(
    "../../../../ossia-integrations/resources/skill/ossia/references/chinese-ensemble.ly"
);

const ERHU_JIANPU_SAMPLE: &str = r#"% ossia:notation=jianpu
\version "2.26.0"
\score {
  \new Staff = "erhu" \with {
    instrumentName = "二胡"
    midiInstrument = "violin"
  } {
    \key g \mixolydian
    \time 4/4
    \tempo 4 = 76
    g'4\downbow( a'8 c'') d''4\upbow c''8( a') |
    g'4\downbow\glissando e'8( d') e'2\upbow |
    g'8\downbow( a' c'' d'') e''4\upbow d''8( c'') |
    a'4\downbow( g'8 e') g'2\upbow \bar "|."
  }
  \layout {}
  \midi {}
}
"#;

#[test]
fn chinese_instrument_skill_is_concise_and_available_in_both_languages() {
    let home = tempfile::tempdir().unwrap();
    let skill = agent_read(home.path(), "arrange-chinese-instruments").unwrap();
    let chinese = BUILTIN_SKILLS
        .get_file("arrange-chinese-instruments/SKILL.zh-CN.md")
        .unwrap()
        .contents_utf8()
        .unwrap();
    assert!(skill.content.lines().count() <= 20);
    assert!(chinese.lines().count() <= 15);
    assert!(skill.content.contains("references/chinese-ensemble.ly"));
    assert!(chinese.contains("references/chinese-ensemble.ly"));
    assert_eq!(
        parse(&skill.content).unwrap().description,
        skill.skill.description
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_chinese_starter_and_jianpu_route_dedicated_sounds() {
    let home = tempfile::tempdir().unwrap();
    let context = RunContext::default();
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let engine = Arc::new(Engine::verify(&root, &home.path().join("scratch"), &context).unwrap());
    let library = Library::open(&home.path().join("library")).unwrap();
    let runtime = Runtime::new(library, engine.clone(), "http://127.0.0.1:3211".into());
    let cases: [(&str, &[SampleInstrument]); 2] = [
        (ERHU_JIANPU_SAMPLE, &[SampleInstrument::Erhu]),
        (
            CHINESE_ENSEMBLE_STARTER,
            &[
                SampleInstrument::Flute,
                SampleInstrument::Guzheng,
                SampleInstrument::Erhu,
                SampleInstrument::Cello,
            ],
        ),
    ];
    for (index, (source, expected)) in cases.into_iter().enumerate() {
        let outcome = runtime
            .library
            .import(
                engine.as_ref(),
                ImportRequest {
                    title: &format!("Chinese starter {index}"),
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
            Some(4),
            "case {index}: {:?}",
            outcome.report.measure_count_reason
        );
        let doc = outcome
            .document
            .unwrap_or_else(|| panic!("case {index}: {:?}", outcome.report));
        let render = runtime.context(doc.document_id).unwrap().render.unwrap();
        assert_eq!(render.manifest.pages.len(), 1, "case {index}");
        let playback = runtime.playback(&render.render_key).unwrap();
        assert!(!playback.notes.is_empty(), "case {index}");
        for instrument in expected {
            assert!(
                playback
                    .notes
                    .iter()
                    .any(|note| note.instrument == *instrument),
                "case {index}: expected {instrument:?} in playback parts {:?}",
                playback.parts
            );
        }
    }
}
