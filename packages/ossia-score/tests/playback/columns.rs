use super::*;

#[test]
fn simultaneous_voices_choose_visible_ink_independent_of_source_order() {
    let head = |id, x| Anchor {
        id,
        x,
        rest_length: None,
        graphic_id: None,
        half_width: 0.6,
        system: Some((1, 0)),
        projectable: false,
    };
    let mut anchors = [
        head("right", 23.),
        head("middle", 22.),
        head("left", 21.),
        Anchor {
            system: None,
            ..head("unknown", 1.)
        },
        Anchor {
            rest_length: Some(1.),
            ..head("centered", 35.)
        },
    ];
    assert_eq!(representative(&mut anchors, None).id, "middle");
    assert_eq!(
        representative(&mut anchors, Some(head("next", 21.9))).id,
        "left"
    );
    anchors.reverse();
    assert_eq!(representative(&mut anchors, None).id, "middle");
}

#[test]
fn silent_columns_follow_subdivisions_instead_of_the_centered_bar_rest() {
    let rest = |id, x, length| Anchor {
        id,
        x,
        rest_length: Some(length),
        graphic_id: None,
        half_width: 0.6,
        system: Some((1, 0)),
        projectable: false,
    };
    let mut anchors = [rest("bar", 40., 1.), rest("beat", 12., 0.25)];
    assert_eq!(representative(&mut anchors, None).id, "beat");
}

#[test]
fn centered_rest_uses_written_spacing_only_when_it_would_pass_the_next_column() {
    let head = Anchor {
        id: "head",
        graphic_id: None,
        half_width: 0.6,
        system: Some((1, 0)),
        projectable: false,
        x: 10.,
        rest_length: None,
    };
    let rest = Anchor {
        id: "rest",
        projectable: true,
        x: 50.,
        rest_length: Some(1.),
        ..head
    };
    let mut columns = [(0, head), (1, rest), (4, Anchor { x: 30., ..head })];
    assert_eq!(projected_positions(&columns)[1], Some(15.));
    assert_eq!(projected_positions(&columns[1..])[0], Some(30.));
    for system in [None, Some((1, 1)), Some((2, 0))] {
        columns[2].1.system = system;
        assert_eq!(projected_positions(&columns)[1], None);
    }
    columns[2].1 = head;
    columns[1].1.projectable = false;
    assert_eq!(projected_positions(&columns)[1], None);
    columns[1].1 = rest;
    columns[2].1.x = 60.;
    assert_eq!(projected_positions(&columns)[1], None);
}

#[test]
fn consecutive_centered_rests_do_not_move_past_a_later_subdivision() {
    let head = Anchor {
        id: "head",
        graphic_id: None,
        half_width: 0.6,
        system: Some((1, 0)),
        projectable: false,
        x: 10.,
        rest_length: None,
    };
    let rest = Anchor {
        id: "rest",
        projectable: true,
        x: 50.,
        rest_length: Some(1.),
        ..head
    };
    let columns = [
        (0, head),
        (1, rest),
        (2, Anchor { x: 60., ..rest }),
        (3, Anchor { x: 40., ..head }),
    ];
    assert_eq!(
        projected_positions(&columns),
        [None, Some(20.), Some(30.), None]
    );
}

#[test]
fn overlapping_heads_keep_written_order_within_one_system() {
    let head = Anchor {
        id: "a",
        graphic_id: None,
        half_width: 0.6,
        system: Some((1, 0)),
        projectable: false,
        x: 11.,
        rest_length: None,
    };
    let mut columns = [
        (0, head),
        (1, Anchor { x: 10.8, ..head }),
        (2, Anchor { x: 15., ..head }),
    ];
    let xs = projected_positions(&columns);
    assert!(xs[0].unwrap_or(11.) <= xs[1].unwrap_or(10.8));
    assert_eq!(xs[2], None);
    columns[0].1.system = Some((1, 1));
    assert_eq!(projected_positions(&columns), [None; 3]);
}

#[test]
fn centered_rests_displaced_in_both_directions_share_the_same_interval() {
    let head = Anchor {
        id: "a",
        graphic_id: None,
        system: Some((1, 0)),
        projectable: false,
        x: 10.,
        half_width: 0.6,
        rest_length: None,
    };
    let rest = Anchor {
        x: 5.,
        projectable: true,
        ..head
    };
    let columns = [
        (0, head),
        (1, rest),
        (2, Anchor { x: 30., ..rest }),
        (3, Anchor { x: 16., ..head }),
    ];
    assert_eq!(
        projected_positions(&columns),
        [None, Some(12.), Some(14.), None]
    );
}

#[test]
fn anticipated_grace_does_not_pass_an_intervening_voice() {
    let head = Anchor {
        id: "head",
        graphic_id: None,
        half_width: 0.5,
        system: Some((1, 0)),
        projectable: false,
        x: 10.,
        rest_length: None,
    };
    let grace = Anchor {
        id: "grace",
        projectable: true,
        x: 20.,
        ..head
    };
    let intervening = Anchor { x: 16., ..head };
    let columns = [
        (0, head),
        (2, grace),
        (3, intervening),
        (4, Anchor { x: 22., ..head }),
    ];
    assert_eq!(projected_positions(&columns)[1], Some(14.));
}
