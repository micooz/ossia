use super::*;
use std::io::Cursor;

fn png() -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        8,
        6,
        image::Rgba([0, 0, 0, 0]),
    ))
    .write_to(&mut bytes, ImageFormat::Png)
    .unwrap();
    bytes.into_inner()
}

fn run(output: &Path, scale: f64, bytes: &[u8]) -> Result<Value> {
    resize("/tmp/source.png", &output.to_string_lossy(), scale, bytes)
}

#[test]
fn creates_scaled_png_without_overwriting() {
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("result.png");
    let result = run(&output, 2.0, &png()).unwrap();
    assert_eq!(
        (result["width"].as_u64(), result["height"].as_u64()),
        (Some(16), Some(12))
    );
    let img = image::open(&output).unwrap().to_rgb8();
    assert_eq!(img.get_pixel(0, 0).0, [255, 255, 255]);
    let first = std::fs::read(&output).unwrap();
    assert!(run(&output, 2.0, &png()).is_err());
    assert_eq!(std::fs::read(output).unwrap(), first);
}

#[test]
fn rejects_invalid_scale_path_and_images() {
    let temp = tempfile::tempdir().unwrap();
    assert!(run(&temp.path().join("out.png"), 0.5, &png()).is_err());
    assert!(run(Path::new("relative.png"), 2.0, &png()).is_err());
    assert!(run(&temp.path().join("out.jpg"), 2.0, &png()).is_err());
    assert!(run(&temp.path().join("out.png"), 2.0, b"bad").is_err());
}

#[test]
fn rejects_outputs_above_pixel_budget() {
    let temp = tempfile::tempdir().unwrap();
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(image::RgbImage::new(1_100, 1_100))
        .write_to(&mut bytes, ImageFormat::Png)
        .unwrap();
    let output = temp.path().join("out.png");
    assert!(run(&output, 4.0, bytes.get_ref()).is_err());
    assert!(!output.exists());
}
