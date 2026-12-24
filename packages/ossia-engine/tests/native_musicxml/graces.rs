use super::*;

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_grace_notes() {
    check_export(
        "grace-notes",
        r#"\version "2.26.0"
{ \time 2/4
  \grace { <c' e'>16[ d'16] } e'4 \acciaccatura fis'16 g'4 |
  \appoggiatura a'8 b'2 |
}"#,
        |_, measures| {
            let notes = named(measures[0], "note");
            assert_eq!(notes.len(), 6);
            for index in [0, 1, 2, 4] {
                let note = notes[index];
                assert_eq!(value(note, "type"), "16th");
                assert!(named(note, "duration").is_empty());
                let slash = if index == 4 { "yes" } else { "no" };
                assert_eq!(named(note, "grace")[0].attribute("slash"), Some(slash));
            }
            assert_eq!(named(notes[1], "chord").len(), 1);
            assert_eq!(named(notes[0], "beam")[0].text(), Some("begin"));
            assert_eq!(named(notes[2], "beam")[0].text(), Some("end"));
            assert_eq!(value(notes[3], "duration"), value(notes[5], "duration"));
            let slur = |note: Node<'_, '_>| {
                named(named(note, "notations")[0], "slur")[0]
                    .attribute("type")
                    .unwrap()
                    .to_owned()
            };
            assert_eq!(slur(notes[4]), "start");
            assert_eq!(slur(notes[5]), "stop");
            let appoggiatura = named(measures[1], "note")[0];
            assert_eq!(value(appoggiatura, "type"), "eighth");
            assert_eq!(
                named(appoggiatura, "grace")[0].attribute("slash"),
                Some("no")
            );
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_goldberg_aria() {
    check_export(
        "goldberg-aria",
        include_str!("../../../../tests/fixtures/musicxml/bach-goldberg-aria.ly"),
        |root, measures| {
            assert_eq!(measures.len(), 32);
            let graces = root.descendants().filter(|node| node.has_tag_name("grace"));
            assert_eq!(graces.clone().count(), 27);
            assert!(graces
                .into_iter()
                .all(|g| g.attribute("slash") == Some("no")));
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_grace_pickup_cross_staff() {
    check_export(
        "grace-pickup-cross-staff",
        r#"\version "2.26.0"
\new PianoStaff <<
  \new Staff = "upper" \new Voice {
    \partial 4
    \grace { c'16[ \change Staff = "lower" d'] \change Staff = "upper" }
    e'4 | f'1 |
  }
  \new Staff = "lower" { \clef bass \acciaccatura d16 c4 | c1 | }
>>"#,
        |_, measures| {
            assert_eq!(measures[0].attribute("number"), Some("0"));
            assert_eq!(measures[0].attribute("implicit"), Some("yes"));
            let notes = named(measures[0], "note");
            assert_eq!(notes.len(), 5);
            assert_eq!(
                notes.iter().map(|n| value(*n, "voice")).collect::<Vec<_>>(),
                ["1", "1", "1", "2", "2"]
            );
            assert_eq!(
                notes.iter().map(|n| value(*n, "staff")).collect::<Vec<_>>(),
                ["1", "2", "1", "2", "2"]
            );
            assert_eq!(named(notes[0], "beam")[0].text(), Some("begin"));
            assert_eq!(named(notes[1], "beam")[0].text(), Some("end"));
            assert_eq!(named(notes[3], "grace")[0].attribute("slash"), Some("yes"));
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_grace_with_tie_and_tuplet() {
    check_export(
        "grace-with-tie-and-tuplet",
        r#"\version "2.26.0"
{
  \tuplet 3/2 { c'8 d' e' } \grace { f'16~ } f'4
  \tuplet 3/2 { \grace { e'16 } d'8 e' f' } g'4 |
}"#,
        |_, measures| {
            let notes = named(measures[0], "note");
            assert_eq!(named(notes[3], "tie")[0].attribute("type"), Some("start"));
            assert_eq!(named(notes[4], "tie")[0].attribute("type"), Some("stop"));
            assert!(named(notes[5], "time-modification").is_empty());
            assert_eq!(named(notes[6], "time-modification").len(), 1);
        },
    );
}
