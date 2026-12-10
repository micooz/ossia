use super::*;

#[test]
fn minimum_rectangle_matches_opencv_for_diagonal_staff_fragment() {
    let points = [
        [1562, 1647],
        [1563, 1646],
        [1564, 1647],
        [1565, 1650],
        [1565, 1647],
        [1566, 1649],
        [1566, 1648],
        [1562, 1647],
    ];
    let rect = min_area_rect(&points);
    assert!((rect.angle + 45.0).abs() < 1e-3, "{rect:?}");
    assert!((rect.w - 2.12132).abs() < 1e-3, "{rect:?}");
    assert!((rect.h - 4.24264).abs() < 1e-3, "{rect:?}");
}
