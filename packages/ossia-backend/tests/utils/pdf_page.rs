use super::*;
use lopdf::{dictionary, Document, Object, Stream};

fn sample_pdf() -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let pages = doc.new_object_id();
    let content = doc.add_object(Stream::new(
        dictionary! {},
        b"0 0 0 rg 10 10 20 20 re f".to_vec(),
    ));
    let first = doc.add_object(dictionary! {"Type" => "Page", "Parent" => pages, "MediaBox" => vec![0.into(), 0.into(), 200.into(), 300.into()], "Contents" => content});
    let second = doc.add_object(dictionary! {"Type" => "Page", "Parent" => pages, "MediaBox" => vec![0.into(), 0.into(), 200.into(), 300.into()], "CropBox" => vec![0.into(), 0.into(), 100.into(), 200.into()], "Rotate" => 90, "Contents" => content});
    doc.objects.insert(pages, Object::Dictionary(dictionary! {"Type" => "Pages", "Kids" => vec![first.into(), second.into()], "Count" => 2}));
    let root = doc.add_object(dictionary! {"Type" => "Catalog", "Pages" => pages});
    doc.trailer.set("Root", root);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    bytes
}

#[test]
fn renders_selected_page_and_respects_rotation_and_crop() {
    let (png, result) = render_bytes(sample_pdf(), 2, 72).unwrap();
    assert_eq!(result["pageCount"], 2);
    assert_eq!(
        (result["width"].as_u64(), result["height"].as_u64()),
        (Some(200), Some(100))
    );
    let image = image::load_from_memory(&png).unwrap().to_rgb8();
    assert_eq!(image.get_pixel(0, 0).0, [255, 255, 255]);
    assert!(image.pixels().any(|pixel| pixel.0 == [0, 0, 0]));
}

#[test]
fn recognition_rasterization_preserves_page_order_and_existing_files() {
    let root = tempfile::tempdir().unwrap();
    let input = root.path().join("input.pdf");
    let pages = root.path().join("pages");
    fs::create_dir(&pages).unwrap();
    fs::write(&input, sample_pdf()).unwrap();
    assert!(rasterize_pdf_for_recognition(&input, &pages, 1).is_err());
    assert_eq!(fs::read_dir(&pages).unwrap().count(), 0);
    let paths = rasterize_pdf_for_recognition(&input, &pages, 2).unwrap();
    assert_eq!(paths.len(), 2);
    assert_eq!(paths[0].file_name().unwrap(), "page-0001.png");
    assert_eq!(paths[1].file_name().unwrap(), "page-0002.png");
    let original = fs::read(&paths[0]).unwrap();
    assert!(original.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert!(rasterize_pdf_for_recognition(&input, &pages, 2).is_err());
    assert_eq!(fs::read(&paths[0]).unwrap(), original);
}

#[test]
fn recognition_at_dpi_rounds_fractional_pages_up_to_full_pixels() {
    let mut doc = Document::load_mem(&sample_pdf()).unwrap();
    let first = *doc.get_pages().get(&1).unwrap();
    doc.get_object_mut(first)
        .unwrap()
        .as_dict_mut()
        .unwrap()
        .set(
            "MediaBox",
            vec![0.into(), 0.into(), 360.into(), Object::Real(492.72)],
        );
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("score.pdf");
    let output = temp.path().join("pages");
    fs::write(&input, bytes).unwrap();
    fs::create_dir(&output).unwrap();
    let pages = rasterize_pdf_for_recognition_at_dpi(&input, &output, 2, 300).unwrap();
    let page = image::open(&pages[0]).unwrap();
    assert_eq!((page.width(), page.height()), (1500, 2054));
}

#[test]
fn rejects_invalid_input_page_and_dimensions() {
    assert!(render_bytes(b"not a pdf".to_vec(), 1, 300).is_err());
    assert!(render_bytes(sample_pdf(), 0, 300).is_err());
    assert!(render_bytes(sample_pdf(), 3, 300).is_err());
    assert!(render_bytes(sample_pdf(), 1, 601).is_err());
    assert!(render_bytes(sample_pdf(), 1, 1).is_err());
    let mut huge = Document::load_mem(&sample_pdf()).unwrap();
    let first = *huge.get_pages().get(&1).unwrap();
    huge.get_object_mut(first)
        .unwrap()
        .as_dict_mut()
        .unwrap()
        .set(
            "MediaBox",
            vec![0.into(), 0.into(), 20_000.into(), 20_000.into()],
        );
    let mut bytes = Vec::new();
    huge.save_to(&mut bytes).unwrap();
    assert!(render_bytes(bytes, 1, 300).unwrap_err().contains("limit"));
    let temp = tempfile::tempdir().unwrap();
    assert!(render("/tmp/in.pdf", "relative.png", 1, 300, &sample_pdf()).is_err());
    let output = temp.path().join("out.png");
    fs::write(&output, b"existing").unwrap();
    assert!(render(
        "/tmp/in.pdf",
        output.to_str().unwrap(),
        1,
        300,
        &sample_pdf()
    )
    .is_err());
    assert_eq!(fs::read(output).unwrap(), b"existing");
}
