use super::*;

#[test]
fn simultaneous_voices_choose_visible_ink_independent_of_source_order() {
    let head = |id, x| Anchor {
        id,
        x,
        rest_length: None,
        system: Some((1, 0)),
        centered: false,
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
    assert_eq!(representative(&mut anchors).id, "middle");
    anchors.reverse();
    assert_eq!(representative(&mut anchors).id, "middle");
}

#[test]
fn silent_columns_follow_subdivisions_instead_of_the_centered_bar_rest() {
    let rest = |id, x, length| Anchor {
        id,
        x,
        rest_length: Some(length),
        system: Some((1, 0)),
        centered: false,
    };
    let mut anchors = [rest("bar", 40., 1.), rest("beat", 12., 0.25)];
    assert_eq!(representative(&mut anchors).id, "beat");
}

#[test]
fn centered_rest_uses_written_spacing_only_when_it_would_pass_the_next_column() {
    let head = Anchor {
        id: "head",
        system: Some((1, 0)),
        centered: false,
        x: 10.,
        rest_length: None,
    };
    let rest = Anchor {
        id: "rest",
        centered: true,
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
    columns[1].1.centered = false;
    assert_eq!(projected_positions(&columns)[1], None);
    columns[1].1 = rest;
    columns[2].1.x = 60.;
    assert_eq!(projected_positions(&columns)[1], None);
}

#[test]
fn consecutive_centered_rests_do_not_move_past_a_later_subdivision() {
    let head = Anchor {
        id: "head",
        system: Some((1, 0)),
        centered: false,
        x: 10.,
        rest_length: None,
    };
    let rest = Anchor {
        id: "rest",
        centered: true,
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
