use super::plan;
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
    assert!(plan(&index, &layout, 480, 1440).is_some());
    assert!(plan(&index, &layout, 480, 960).is_none());
}
