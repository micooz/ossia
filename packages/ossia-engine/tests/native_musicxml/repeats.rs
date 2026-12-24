use super::*;

type Ending<'a> = (&'a str, &'a str, &'a str, &'a str);
type Repeat<'a> = (&'a str, &'a str, &'a str, Option<&'a str>);

fn barlines<'a>(measures: &[Node<'a, '_>]) -> (Vec<Ending<'a>>, Vec<Repeat<'a>>) {
    let mut endings = Vec::new();
    let mut repeats = Vec::new();
    for measure in measures {
        let number = measure.attribute("number").unwrap();
        for barline in named(*measure, "barline") {
            let side = barline.attribute("location").unwrap();
            for ending in named(barline, "ending") {
                endings.push((
                    number,
                    side,
                    ending.attribute("number").unwrap(),
                    ending.attribute("type").unwrap(),
                ));
            }
            for repeat in named(barline, "repeat") {
                repeats.push((
                    number,
                    side,
                    repeat.attribute("direction").unwrap(),
                    repeat.attribute("times"),
                ));
            }
        }
    }
    (endings, repeats)
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_repeat() {
    check_export(
        "repeat",
        include_str!("../../../../tests/fixtures/musicxml/repeat.ly"),
        |_, _| {},
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_doraemon_three_endings() {
    check_export(
        "doraemon-three-endings",
        include_str!("../../../../tests/fixtures/musicxml/doraemon-original.ly"),
        |_, measures| {
            let (endings, repeats) = barlines(&measures);
            assert_eq!(measures.len(), 49);
            assert_eq!(
                endings,
                [
                    ("27", "left", "1", "start"),
                    ("34", "right", "1", "stop"),
                    ("35", "left", "2", "start"),
                    ("42", "right", "2", "stop"),
                    ("43", "left", "3", "start"),
                    ("49", "right", "3", "discontinue"),
                ]
            );
            assert_eq!(
                repeats,
                [
                    ("9", "left", "forward", None),
                    ("34", "right", "backward", None),
                    ("42", "right", "backward", None),
                ]
            );
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_shared_endings() {
    check_export(
        "shared-endings",
        r#"\version "2.26.0"
{
  \repeat volta 5 {
    c'1
    \alternative { \volta 1,2 { d'1 } \volta 3 { e'1 } \volta 4,5 { f'1 } }
  }
  \repeat volta 3 { g'1 }
}"#,
        |_, measures| {
            let (endings, repeats) = barlines(&measures);
            assert_eq!(
                endings,
                [
                    ("2", "left", "1,2", "start"),
                    ("2", "right", "1,2", "stop"),
                    ("3", "left", "3", "start"),
                    ("3", "right", "3", "stop"),
                    ("4", "left", "4,5", "start"),
                    ("4", "right", "4,5", "stop"),
                ]
            );
            assert_eq!(
                repeats,
                [
                    ("1", "left", "forward", None),
                    ("2", "right", "backward", Some("3")),
                    ("3", "right", "backward", None),
                    ("4", "right", "backward", None),
                    ("5", "left", "forward", None),
                    ("5", "right", "backward", Some("3")),
                ]
            );
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_implicit_final_pass() {
    check_export(
        "implicit-final-pass",
        r#"\version "2.26.0"
{ \repeat volta 2 { c'1 } \alternative { \volta 1 { d'1 } } e'1 }"#,
        |_, measures| {
            let (endings, repeats) = barlines(&measures);
            assert_eq!(
                endings,
                [("2", "left", "1", "start"), ("2", "right", "1", "stop")]
            );
            assert_eq!(
                repeats,
                [
                    ("1", "left", "forward", None),
                    ("2", "right", "backward", None),
                ]
            );
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_mid_measure_repeat() {
    check_export(
        "mid-measure-repeat",
        r#"\version "2.26.0"
{ \time 4/4
  \repeat volta 2 { \partial 4 c'4 | d'1 | e'2. }
  \repeat volta 2 { f'4 | g'1 | a'2. }
}"#,
        |_, measures| {
            let measure_lengths = measures
                .iter()
                .map(|&m| {
                    named(m, "note")
                        .iter()
                        .map(|&n| value(n, "duration").parse::<i64>().unwrap())
                        .sum::<i64>()
                })
                .collect::<Vec<_>>();
            let divisions = value(named(measures[0], "attributes")[0], "divisions")
                .parse::<i64>()
                .unwrap();
            assert_eq!(
                measure_lengths
                    .iter()
                    .map(|l| l / divisions)
                    .collect::<Vec<_>>(),
                [1, 4, 3, 1, 4, 3]
            );
            assert_eq!(measures[2].attribute("number"), Some("2"));
            assert_eq!(measures[3].attribute("number"), Some("2.1"));
            assert_eq!(measures[3].attribute("implicit"), Some("yes"));
            assert_eq!(measures[4].attribute("number"), Some("3"));
            for (at, direction) in [
                (0, "forward"),
                (2, "backward"),
                (3, "forward"),
                (5, "backward"),
            ] {
                assert_eq!(
                    named(named(measures[at], "barline")[0], "repeat")[0].attribute("direction"),
                    Some(direction)
                );
            }
        },
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_sor_original() {
    check_export(
        "sor-original",
        include_str!("../../../../tests/fixtures/musicxml/sor-original.ly"),
        |root, measures| {
            let parts = named(root, "part");
            assert_eq!(measures.len(), 26);
            assert_eq!(parts.len(), 2);
            for staff in [measures, named(parts[1], "measure")] {
                assert_eq!(staff.len(), 26);
                assert_eq!(staff[9].attribute("implicit"), Some("yes"));
                let repeats = staff
                    .iter()
                    .flat_map(|&measure| {
                        named(measure, "barline")
                            .into_iter()
                            .flat_map(|barline| named(barline, "repeat"))
                            .map(move |r| {
                                (
                                    measure.attribute("number"),
                                    r.attribute("direction"),
                                    r.attribute("times"),
                                )
                            })
                    })
                    .collect::<Vec<_>>();
                assert_eq!(
                    repeats,
                    [
                        (Some("0"), Some("forward"), None),
                        (Some("8"), Some("backward"), Some("2")),
                        (Some("8.1"), Some("forward"), None),
                        (Some("24"), Some("backward"), Some("2")),
                    ]
                );
                let tied = named(staff[19], "note")
                    .into_iter()
                    .flat_map(|note| {
                        named(note, "tie").into_iter().map(move |tie| {
                            (
                                value(named(note, "pitch")[0], "step"),
                                tie.attribute("type"),
                            )
                        })
                    })
                    .collect::<Vec<_>>();
                assert_eq!(tied, [("E", Some("start")), ("E", Some("stop"))]);
            }
        },
    );
}
