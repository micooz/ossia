use super::{order::MidiOrder, plan};
use crate::{build_index, build_layout, SvgPage};

#[test]
fn identical_attacks_in_the_tail_cannot_prove_an_unfolded_performance() {
    let source = r"music = { \repeat volta 2 { c'4 } c'4 } \score { \new Staff \music }";
    let index = build_index(source);
    let heads = source
        .match_indices("c'4")
        .enumerate()
        .map(|(i, (start, _))| {
            format!(
                r#"<g data-ossia-kind="NoteHead" data-ossia-id="n{i}" data-ossia-staff="0"
            data-ossia-source="{start}:{}" data-ossia-note="60,{i},4,0,1"
            data-ossia-timing="{i},4,1,4" data-ossia-bounds="10 10 12 12"/>"#,
                start + 3
            )
        })
        .collect::<String>();
    let svg = format!(r#"<svg viewBox="0 0 100 60">{heads}</svg>"#);
    let layout = build_layout(&index, &[SvgPage { page: 1, svg: &svg }]).unwrap();
    assert!(plan(&index, &layout, 480, 1440, MidiOrder::Unfolded).is_some());
    assert!(plan(&index, &layout, 480, 960, MidiOrder::Unfolded).is_none());
}

#[test]
fn ending_brackets_on_one_staff_require_matching_first_passes() {
    let upper = r"\repeat volta 2 { c'4 } \alternative { \volta 1 { d'4 } \volta 2 { e'4 } }";
    let lower = r"\repeat volta 2 { c4 d4 } e4";
    for (first, second, compatible) in [
        (upper, lower, true),
        (lower, upper, true),
        (upper, r"\repeat volta 2 { c4 } d4 e4", false),
        (upper, r"\repeat volta 3 { c4 d4 } e4", false),
    ] {
        let source =
            format!(r"\score {{ << \new Staff {{ {first} }} \new Staff {{ {second} }} >> }}");
        let index = build_index(&source);
        let mut svg = String::from(r#"<svg viewBox="0 0 100 60">"#);
        for (i, token) in ["c'4", "d'4", "e'4", "c4", "d4", "e4"].iter().enumerate() {
            let start = source.find(token).unwrap();
            let beat = i % 3;
            svg.push_str(&format!(
                r#"<g data-ossia-kind="NoteHead" data-ossia-id="n{i}" data-ossia-staff="{}"
                data-ossia-source="{start}:{}" data-ossia-note="60,{beat},4,0,1"
                data-ossia-timing="{beat},4,1,4" data-ossia-bounds="10 10 12 12"/>"#,
                i / 3,
                start + token.len()
            ));
        }
        svg.push_str("</svg>");
        let layout = build_layout(&index, &[SvgPage { page: 1, svg: &svg }]).unwrap();
        for (mode, end) in [(MidiOrder::Folded, 1440), (MidiOrder::Unfolded, 1920)] {
            let plan = plan(&index, &layout, 480, end, mode);
            assert_eq!(plan.is_some(), compatible, "{source}");
            if let Some(plan) = plan {
                let order = plan.bar_order(&[0, 480, 960]).unwrap();
                assert_eq!(
                    order.iter().map(|v| v.bar).collect::<Vec<_>>(),
                    [0, 1, 0, 2]
                );
                assert_eq!(
                    order.iter().map(|v| v.passes[0].pass).collect::<Vec<_>>(),
                    [1, 1, 2, 2]
                );
                assert!(plan.bar_order(&[0, 960]).is_none());
            }
        }
    }
}
