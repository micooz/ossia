use super::*;
#[test]
fn simultaneous_and_repeated_notes_have_finite_repair_features() {
    let note = |key, on| Note {
        on,
        off: on + 0.2,
        key,
        slot: 0,
        conf: 0.75,
    };
    let ns = [note(60, 0.), note(67, 0.), note(60, 0.1)];
    let c = context(&ns);
    assert_eq!(c.len(), 3 * 8);
    assert!(c.iter().all(|x| x.is_finite()));
    let g = grid(&[0., 0., 0.1]);
    assert_eq!(g.len(), 3 * 28);
    assert!(g.iter().all(|x| x.is_finite()));
}
