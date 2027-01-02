use super::*;

#[test]
fn indexed_page_keeps_transparency_and_dimensions() {
    let mut input = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut input, 2, 1);
        encoder.set_color(ColorType::Rgba);
        encoder.set_depth(BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&[0, 0, 0, 0, 255, 0, 0, 255])
            .unwrap();
    }
    let page = BASE64_STANDARD.encode(input);
    for quality in [30, 90, 99] {
        let bytes = BASE64_STANDARD
            .decode(quantize(&page, quality).unwrap())
            .unwrap();
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND);
        let mut reader = decoder.read_info().unwrap();
        assert_eq!(reader.info().size(), (2, 1));
        assert_eq!(reader.info().color_type, ColorType::Indexed);
        let mut pixels = [0; 8];
        reader.next_frame(&mut pixels).unwrap();
        assert_eq!(pixels[3], 0);
        assert_eq!(pixels[7], 255);
    }
    assert!(quantize(&page, 29).is_err());
    assert!(quantize(&page, 100).is_err());
    assert!(quantize("invalid", 90).is_err());
}
