#[test]
fn preview_keeps_the_grab_offset_even_if_the_event_lags_the_trackpad() {
    use super::{preview_origin, NSPoint};
    let image = NSPoint::new(300., 100.);
    let grab = NSPoint::new(345., 160.);
    for (x, y) in [(345., 160.), (515., 160.), (140., 80.), (2., 8.)] {
        assert_eq!(
            preview_origin(image, grab, NSPoint::new(x, y)),
            NSPoint::new(x - 45., y - 60.)
        );
    }
}

#[test]
fn preview_only_accepts_the_bounded_ossia_png() {
    use super::{image_data, valid_preview_header};
    let html = r#"<html><span data-ossia-preview="data:image/png;base64,abc="></span></html>"#;
    assert_eq!(image_data(html), Some("abc="));
    assert!(image_data(&html.replace("image/png", "image/svg+xml")).is_none());
    assert!(image_data(&html.replace("data:image/png;base64,", "https://example.org/")).is_none());
    assert!(image_data(&html.replace("data-ossia-preview", "src")).is_none());

    let mut header = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    header.extend(360_u32.to_be_bytes());
    header.extend(292_u32.to_be_bytes());
    assert!(valid_preview_header(&header));
    assert!(!valid_preview_header(&header[..23]));
    header[16] = 1;
    assert!(!valid_preview_header(&header));
}
