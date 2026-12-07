use super::*;

#[test]
fn transparency_is_composited_on_white_before_grayscale() {
    assert_eq!(gray([0, 0, 0, 0]), 255);
    assert_eq!(gray([0, 0, 0, 255]), 0);
    assert_eq!(gray([255, 0, 0, 255]), 76);
    assert_eq!(gray([0, 0, 0, 128]), 127);
}

#[test]
#[ignore = "requires pinned models and the rendered repeat-endings fixture"]
fn repeat_endings_span_two_measures_in_recognized_musicxml() {
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let page = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_ENDINGS_PNG").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("score.xml");
    recognize_raster_pages(&models, &[page], &output).unwrap();
    let xml = std::fs::read_to_string(output).unwrap();
    for (measure, number, kind) in [
        (3, "1", "start"),
        (4, "1", "stop"),
        (5, "2", "start"),
        (6, "2", "stop"),
    ] {
        let start = xml
            .find(&format!("<measure number=\"{measure}\">"))
            .unwrap();
        let end = xml[start..].find("</measure>").unwrap() + start;
        assert!(xml[start..end].contains(&format!("<ending number=\"{number}\" type=\"{kind}\"/>")));
    }
}

#[test]
#[ignore = "unsupported cross-system ending; requires pinned models and rendered fixture"]
fn repeat_ending_crosses_a_system_break() {
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let page = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_CROSS_SYSTEM_PNG").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("score.xml");
    recognize_raster_pages(&models, &[page], &output).unwrap();
    let xml = std::fs::read_to_string(output).unwrap();
    for (measure, number, kind) in [
        (3, "1", "start"),
        (4, "1", "stop"),
        (5, "2", "start"),
        (6, "2", "stop"),
    ] {
        let start = xml
            .find(&format!("<measure number=\"{measure}\">"))
            .unwrap();
        let end = xml[start..].find("</measure>").unwrap() + start;
        assert!(xml[start..end].contains(&format!("<ending number=\"{number}\" type=\"{kind}\"/>")));
    }
}

#[test]
#[ignore = "unsupported cross-page ending; requires pinned models and rendered fixture"]
fn repeat_ending_crosses_a_page_break() {
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let first = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_CROSS_PAGE_1").unwrap());
    let second = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_CROSS_PAGE_2").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("score.xml");
    recognize_raster_pages(&models, &[first, second], &output).unwrap();
    let xml = std::fs::read_to_string(output).unwrap();
    for (measure, number, kind) in [
        (3, "1", "start"),
        (4, "1", "stop"),
        (5, "2", "start"),
        (6, "2", "stop"),
    ] {
        let start = xml
            .find(&format!("<measure number=\"{measure}\">"))
            .unwrap();
        let end = xml[start..].find("</measure>").unwrap() + start;
        assert!(xml[start..end].contains(&format!("<ending number=\"{number}\" type=\"{kind}\"/>")));
    }
}

#[test]
#[ignore = "unsupported page-boundary ending; requires pinned models and rendered fixture"]
fn ending_closed_before_page_break_does_not_extend() {
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let first = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_PAGE_BOUNDARY_1").unwrap());
    let second = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_PAGE_BOUNDARY_2").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("score.xml");
    recognize_raster_pages(&models, &[first, second], &output).unwrap();
    let xml = std::fs::read_to_string(output).unwrap();
    let start = xml.find("<measure number=\"4\">").unwrap();
    let end = xml[start..].find("</measure>").unwrap() + start;
    assert!(xml[start..end].contains("<ending number=\"1\" type=\"stop\"/>"));
}

#[test]
#[ignore = "unsupported system-boundary ending; requires pinned models and rendered fixture"]
fn ending_closed_before_system_break_does_not_extend() {
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let page = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_ENDING_BOUNDARY_PNG").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("score.xml");
    recognize_raster_pages(&models, &[page], &output).unwrap();
    let xml = std::fs::read_to_string(output).unwrap();
    let start = xml.find("<measure number=\"4\">").unwrap();
    let end = xml[start..].find("</measure>").unwrap() + start;
    assert!(xml[start..end].contains("<ending number=\"1\" type=\"stop\"/>"));
}

#[test]
#[ignore = "requires pinned models and the rendered multi-part ending fixture"]
fn repeat_endings_are_written_for_both_recognized_parts() {
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let page = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MULTIPART_PNG").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("score.xml");
    recognize_raster_pages(&models, &[page], &output).unwrap();
    let xml = std::fs::read_to_string(output).unwrap();
    for id in ["P1", "P2"] {
        let start = xml.find(&format!("<part id=\"{id}\">")).unwrap();
        let end = xml[start..].find("</part>").unwrap() + start;
        let part = &xml[start..end];
        for (measure, number, kind) in [
            (3, "1", "start"),
            (4, "1", "stop"),
            (5, "2", "start"),
            (6, "2", "stop"),
        ] {
            let begin = part
                .find(&format!("<measure number=\"{measure}\">"))
                .unwrap();
            let finish = part[begin..].find("</measure>").unwrap() + begin;
            assert!(part[begin..finish]
                .contains(&format!("<ending number=\"{number}\" type=\"{kind}\"/>")));
        }
        assert!(part.contains("<repeat direction=\"backward\"/>"));
    }
}

#[test]
#[ignore = "requires pinned models and the rendered multimeasure-rest fixture"]
fn misidentified_multi_measure_rest_does_not_silently_lose_measures() {
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let page = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MULTIREST_PNG").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("score.xml");
    let error = recognize_raster_pages(&models, &[page], &output).unwrap_err();
    assert!(format!("{error:#}").contains("multi-measure rest"));
    assert!(!output.exists());
}

#[test]
#[ignore = "known missed multi-rest; requires pinned models and rendered fixture"]
fn short_multi_measure_rest_does_not_silently_lose_measures() {
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let page = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_TWO_REST_PNG").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("score.xml");
    let error = recognize_raster_pages(&models, &[page], &output).unwrap_err();
    assert!(format!("{error:#}").contains("multi-measure rest"));
    assert!(!output.exists());
}

#[test]
#[ignore = "known missed multi-rests; requires pinned models and rendered fixtures"]
fn multi_rest_misread_as_bar_lines_is_not_silently_shortened() {
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let pages = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_REST_CASES").unwrap());
    let dir = tempfile::tempdir().unwrap();
    for count in [4, 6] {
        let page = pages.join(format!("{count}.png"));
        let output = dir.path().join(format!("{count}.xml"));
        let error = recognize_raster_pages(&models, &[page], &output).unwrap_err();
        assert!(
            format!("{error:#}").contains("multi-measure rest"),
            "count {count}: {error:#}"
        );
        assert!(!output.exists());
    }
}

#[test]
#[ignore = "requires pinned ONNX models and the synthetic ink-layout reference"]
fn raster_job_keeps_all_pages_and_never_commits_a_failed_job() {
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let fixtures = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_FIXTURES").unwrap());
    let gray = std::fs::read(fixtures.join("ink-synthetic/gray.bin")).unwrap();
    let temp = tempfile::tempdir().unwrap();
    let png = temp.path().join("page.png");
    image::GrayImage::from_raw(1157, 1637, gray)
        .unwrap()
        .save(&png)
        .unwrap();
    let output = temp.path().join("score.musicxml");
    recognize_raster_pages(&models, &[png.clone(), png.clone()], &output).unwrap();
    let text = std::fs::read_to_string(&output).unwrap();
    assert!(text.matches("<note>").count() >= 140);
    let failure = temp.path().join("failed.musicxml");
    assert!(
        recognize_raster_pages(&models, &[png, temp.path().join("missing.png")], &failure).is_err()
    );
    assert!(!failure.exists());
}
