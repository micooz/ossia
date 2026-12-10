use super::*;

#[test]
fn preserves_pixels_outside_warped_triangles() {
    let mut image = Gray::new(32, 32, 200);
    image.data[28 * 32 + 28] = 42;
    let triangle = [[0.0, 0.0], [15.0, 0.0], [0.0, 15.0]];
    let warped = warp_image(
        &image,
        &[Tri {
            src: triangle,
            dst: triangle,
            mat: Some(get_affine_transform(&triangle, &triangle)),
        }],
    );
    assert_eq!(warped.at(28, 28), 42);
}
