use super::*;

#[test]
fn jpeg_pixels_match_opencv_reference() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/homr/fixtures");
    let actual = decode(&root.join("decoder.jpg")).unwrap();
    let expected = image::open(root.join("decoder-reference.png"))
        .unwrap()
        .to_rgb8();
    let mut bgr = expected.into_raw();
    for pixel in bgr.as_chunks_mut::<3>().0 {
        pixel.swap(0, 2);
    }
    assert_eq!(actual.data, bgr);
}

#[test]
fn jpeg_exif_orientation_matches_opencv_reference() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/homr/fixtures");
    let actual = decode(&root.join("oriented.jpg")).unwrap();
    let expected = image::open(root.join("oriented-reference.png"))
        .unwrap()
        .to_rgb8();
    assert_eq!(
        (actual.w, actual.h),
        (expected.width() as usize, expected.height() as usize)
    );
    let mut bgr = expected.into_raw();
    for pixel in bgr.as_chunks_mut::<3>().0 {
        pixel.swap(0, 2);
    }
    assert_eq!(actual.data, bgr);
}
