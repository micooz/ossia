use super::*;

#[test]
fn numbering_prevents_overlaps_in_xml_order_across_staves() {
    let a = Location(0, 0, 0, 0);
    let b = Location(0, 1, 0, 0);
    let c = Location(0, 0, 1, 0);
    let d = Location(0, 1, 1, 0);
    let ranks = HashMap::from([(a, 0), (c, 1), (b, 2), (d, 3)]);
    let marks = number_slurs(vec![(a, b), (c, d)], &ranks).unwrap();
    assert_eq!(marks[&a], vec![("start", 1)]);
    assert_eq!(marks[&b], vec![("stop", 1)]);
    assert_eq!(marks[&c], vec![("start", 2)]);
    assert_eq!(marks[&d], vec![("stop", 2)]);
}
