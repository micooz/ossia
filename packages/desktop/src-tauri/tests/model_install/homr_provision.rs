use super::*;

#[test]
fn model_download_respects_selected_source() {
    let model = &ossia_backend::homr::models()[0];
    assert_eq!(
        model_url(ossia_types::UpdateSource::Github, model),
        ossia_backend::homr::archive_url(model)
    );
    assert_eq!(
        model_url(ossia_types::UpdateSource::Ossia, model),
        format!(
            "{}/dependencies/{}",
            crate::download_source::OSSIA_SOURCE,
            ossia_backend::homr::archive_path(model)
        )
    );
}

#[tokio::test]
async fn cancelled_download_does_not_install() {
    let stage = tempfile::tempdir().unwrap();
    let (sender, receiver) = tokio::sync::watch::channel(false);
    sender.send(true).unwrap();
    assert!(prepare(
        stage.path(),
        stage.path(),
        ossia_types::UpdateSource::Github,
        receiver,
        Arc::new(|_| {})
    )
    .await
    .is_err());
    assert_eq!(fs::read_dir(stage.path()).unwrap().count(), 0);
}

#[test]
fn extraction_rejects_unexpected_names_and_sizes() {
    use zip::write::SimpleFileOptions;
    let stage = tempfile::tempdir().unwrap();
    let archive = stage.path().join("model.zip");
    let mut zip = zip::ZipWriter::new(File::create(&archive).unwrap());
    zip.start_file("model.onnx", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(b"abc").unwrap();
    zip.finish().unwrap();
    let (_sender, cancelled) = tokio::sync::watch::channel(false);
    assert!(extract(
        &archive,
        &stage.path().join("wrong"),
        "other.onnx",
        3,
        &cancelled
    )
    .is_err());
    assert!(extract(
        &archive,
        &stage.path().join("wrong"),
        "model.onnx",
        4,
        &cancelled
    )
    .is_err());
    let output = stage.path().join("right");
    extract(&archive, &output, "model.onnx", 3, &cancelled).unwrap();
    assert_eq!(fs::read(output).unwrap(), b"abc");
}

#[tokio::test]
#[ignore = "downloads the pinned homr models from GitHub"]
async fn downloads_and_verifies_real_models() {
    let stage = tempfile::tempdir().unwrap();
    let (_sender, receiver) = tokio::sync::watch::channel(false);
    let updates = Arc::new(std::sync::Mutex::new(Vec::new()));
    let recorded = updates.clone();
    prepare(
        stage.path(),
        stage.path(),
        ossia_types::UpdateSource::Github,
        receiver,
        Arc::new(move |value| {
            recorded.lock().unwrap().push(value);
        }),
    )
    .await
    .unwrap();
    ossia_backend::homr::verify_directory(stage.path(), &|| Ok(())).unwrap();
    let files: Vec<_> = fs::read_dir(stage.path()).unwrap().collect();
    assert_eq!(files.len(), ossia_backend::homr::models().len());
    let updates = updates.lock().unwrap();
    assert_eq!(updates.last(), Some(&100));
    assert!(updates.windows(2).all(|pair| pair[0] <= pair[1]));
}
