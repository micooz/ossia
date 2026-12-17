use super::{MidiOrder, Visit};
use crate::build_index;

fn order(index: &crate::ScoreIndex, count: usize) -> Option<Vec<Visit>> {
    super::parse(index, count, MidiOrder::Unfolded, None)
}

fn check(music: &str, expected: &[usize]) {
    let source = format!(r"music = {{ {music} }} \score {{ \new Staff \music }}");
    let index = build_index(&source);
    assert_eq!(
        order(&index, expected.len())
            .unwrap()
            .iter()
            .map(|visit| visit.bar)
            .collect::<Vec<_>>(),
        expected
    );
    assert_eq!(order(&index, expected.len() + 1), None);
}

#[test]
fn consecutive_repeats_and_pickup() {
    check(
        r"\partial 4 g4 | \repeat volta 3 { c1 | } \repeat volta 2 { d1 | e1 | } f1",
        &[0, 1, 1, 1, 2, 3, 2, 3, 4],
    );
}

#[test]
fn first_and_second_endings() {
    check(
        r"\repeat volta 2 { c1 | } \alternative { { d1 | } { e1 | } } f1",
        &[0, 1, 0, 2, 3],
    );
    check(
        r"\repeat volta 3 { c1 | \alternative { \volta 1,2 { d1 | } \volta 3 { e1 | } } } f1",
        &[0, 1, 0, 1, 0, 2, 3],
    );
}

#[test]
fn conflicting_staves_and_excessive_counts_are_rejected() {
    let index = build_index(
        r"upper = { \repeat volta 2 { c1 | } d1 | }
        lower = { c1 | \repeat volta 2 { d1 | } }
        \score { << \new Staff \upper \new Staff \lower >> }",
    );
    assert_eq!(order(&index, 3), None);
    let index =
        build_index(r"music = { \repeat volta 99999999 { c1 | } } \score { \new Staff \music }");
    assert_eq!(order(&index, 2), None);
}

#[test]
fn named_sections_and_alternatives_follow_the_printed_measure_sequence() {
    let index = build_index(
        r"
        intro = { c1 | }
        theme = { d1 | e1 | }
        endingOne = { f1 | }
        endingTwo = { g1 | }
        \score { \new Staff {
            \intro \repeat volta 2 { \theme }
            \alternative { \endingOne \endingTwo }
        } \layout {} \midi {} }",
    );
    assert_eq!(index.rendered_measure_sequence().len(), 5);
    let visits = super::parse(&index, 5, MidiOrder::Folded, None).unwrap();
    assert_eq!(
        visits.iter().map(|v| v.bar).collect::<Vec<_>>(),
        [0, 1, 2, 3, 1, 2, 4]
    );
}

#[test]
fn a_nested_repeat_owns_its_following_alternatives() {
    check(
        r"\repeat volta 2 { c1 | \repeat volta 2 { d1 | } \alternative { { e1 | } { f1 | } } g1 | }",
        &[0, 1, 2, 1, 3, 4, 0, 1, 2, 1, 3, 4],
    );
}
