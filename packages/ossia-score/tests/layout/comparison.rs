use super::layout;
use ossia_score::compare_pages;
use ossia_types::{DifferenceKind, PageDifference};

fn compare(a: &[&str], b: &[&str]) -> Vec<PageDifference> {
    let render = |pages: &[&str]| {
        let svg = pages
            .iter()
            .map(|body| format!(r#"<svg viewBox="0 0 100 140">{body}</svg>"#))
            .collect::<Vec<_>>();
        layout("", &svg)
    };
    let (a, x) = render(a);
    let (b, y) = render(b);
    compare_pages((&a, &x), (&b, &y), &[]).unwrap()
}

#[test]
fn page_text_ignores_reflow_and_generated_numbers() {
    let changes = compare(
        &[r#"<text y="30">First &amp; second</text><text y="120">1</text>"#],
        &[
            "",
            r#"<text y="40">First &#38;</text><text y="50">second</text><text y="120">2</text>"#,
        ],
    );
    assert!(changes.is_empty(), "{changes:?}");
}

#[test]
fn page_text_is_independent_of_measure_mapping() {
    let a = r#"<text y="10">Opening</text><text y="20">End</text>"#;
    let b = r#"<text y="10">Opening</text><g transform="translate(7,12)"><text x="1" y="3" font-size="3"><tspan>新增</tspan></text></g><text y="20">End</text>"#;
    let changes = compare(&[a], &[b]);
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].kind, DifferenceKind::RightOnly);
    assert!(changes[0].left.is_none());
    let mark = changes[0].right.as_ref().unwrap();
    assert_eq!(mark.bounds.x0, 8.);
    assert!(mark.bounds.y0 < 15. && mark.bounds.y1 > 15.);
    assert_eq!(compare(&[b], &[a])[0].kind, DifferenceKind::LeftOnly);
}

#[test]
fn fields_keep_distinct_identities_even_when_values_swap() {
    let fields = |title: &str, composer: &str| {
        format!(
            r#"
    <g data-ossia-kind="header-title" data-ossia-id="t" data-ossia-bounds="2 2 8 6"/>
    <g data-ossia-graphic="t"><text>{title}</text></g>
    <g data-ossia-kind="header-composer" data-ossia-id="c" data-ossia-bounds="5 7 8 9"/>
    <g data-ossia-graphic="c"><text>{composer}</text></g>"#
        )
    };
    let a = fields("甲", "乙");
    let b = fields("乙", "甲");
    assert!(compare(&[&a], &[&a, &a]).is_empty());
    let changes = compare(&[&a], &[&b]);
    assert_eq!(changes.len(), 2);
    assert!(changes.iter().all(|d| d.kind == DifferenceKind::Modified));
}

#[test]
fn glyph_changes_are_independent_of_translation_and_render_ids() {
    let script = |id: &str, path: &str| {
        format!(
            r#"
    <g data-ossia-kind="Script" data-ossia-id="{id}" data-ossia-bounds="1 2 3 4"/>
    <g data-ossia-graphic="{id}"><path d="{path}"/></g>"#
        )
    };
    let a = script("a", "M0 0 L1 1");
    let b = script("b", "M0 0 L1 1");
    assert!(compare(
        &[&a],
        &[&format!(r#"<g transform="translate(10,20)">{b}</g>"#)]
    )
    .is_empty());
    let changes = compare(&[&a], &[&script("c", "M0 0 L2 1")]);
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].element_kind, "Script");
}

#[test]
fn failed_page_does_not_turn_text_into_a_deletion() {
    let (a, x) = layout(
        "",
        &[r#"<svg viewBox="0 0 100 140"><text>Title</text></svg>"#.into()],
    );
    let (b, y) = layout("", &["<svg".into()]);
    assert!(compare_pages((&a, &x), (&b, &y), &[]).is_none());
}

#[test]
fn deleting_the_first_of_two_identical_marks_keeps_the_right_bar() {
    let printed = |music: &str| {
        let source =
            format!(r#"music = {{ {music} }} \score {{ \new Staff \music \layout {{}} }}"#);
        let marks=source.match_indices("^").map(|(pos,_)| {
            let x=if source[..pos].contains('|') {60} else {10};
            format!(r#"<g data-ossia-kind="TextScript" data-ossia-id="s{pos}" data-ossia-source="{pos}:{}" data-ossia-bounds="{x} 2 {} 4"/>
            <g data-ossia-graphic="s{pos}"><text>dolce</text></g>"#,pos+8,x+10)
        }).collect::<String>();
        layout(
            &source,
            &[format!(r#"<svg viewBox="0 0 100 140">{marks}</svg>"#)],
        )
    };
    let (a, x) = printed(r#"c1^"dolce" | d1^"dolce" |"#);
    let (b, y) = printed(r#"c1 | d1^"dolce" |"#);
    let (_, bars) = ossia_score::compare_measures(&a, &b);
    assert_eq!(bars.len(), 1);
    let changes = compare_pages((&a, &x), (&b, &y), &bars).unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].measure_index, Some(0));
    assert_eq!(changes[0].left.as_ref().unwrap().bounds.x0, 10.);
    let (_, bars) = ossia_score::compare_measures(&b, &a);
    let added = compare_pages((&b, &y), (&a, &x), &bars).unwrap();
    assert_eq!(added.len(), 1);
    assert_eq!(added[0].measure_index, Some(0));
    assert_eq!(added[0].right.as_ref().unwrap().bounds.x0, 10.);
}
