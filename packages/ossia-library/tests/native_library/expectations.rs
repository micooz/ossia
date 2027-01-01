use super::*;

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_scale_expectations_gate_commit_before_output() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &RunContext::default())
        .unwrap()
        .with_audio_root(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../resources/audio"));
    let library = Library::open(&work.path().join("library")).unwrap();
    let source = "\\version \"2.26.0\"\n\\header { title = \"Scale\" }\nMusic = { \\time 4/4 c4 d e f | g4 a b c' | }\n\\score { \\new Staff \\Music \\layout {} \\midi {} }";
    let imported = library
        .import(
            &engine,
            ImportRequest {
                title: "Scale",
                input: source.as_bytes(),
                format: InputFormat::Ly,
                confirmation: None,
                author: "test",
            },
            &RunContext::default(),
        )
        .unwrap();
    let music = imported.music.unwrap();
    assert_eq!(music.source.measures, Some(2));
    assert_eq!(
        music
            .performance
            .notes
            .iter()
            .map(|n| n.pitch)
            .collect::<Vec<_>>(),
        [48, 50, 52, 53, 55, 57, 59, 60]
    );
    let doc = imported.document.unwrap();
    let first = &music.performance.notes[0];
    let pitches = vec![60, 62, 64, 65, 67, 69, 71, 72];
    let expect = MusicExpectation {
        note_count: Some(8),
        tracks: vec![TrackExpectation {
            track: first.track,
            channel: first.channel,
            pitches: Some(pitches.clone()),
            notes: Some(
                pitches
                    .iter()
                    .enumerate()
                    .map(|(i, p)| ExpectedNote {
                        pitch: *p,
                        start: QuarterTime::new(i as u64, 1).unwrap(),
                        duration: QuarterTime::new(1, 1).unwrap(),
                    })
                    .collect(),
            ),
        }],
    };
    let edit = library
        .begin_edit(BeginEditRequest {
            document_id: doc.document_id,
            base_version_id: doc.head_version_id,
            expected_source_hash: &doc.source_hash,
            author: "test",
            target_measures: None,
            adopt_workspace: false,
        })
        .unwrap();
    let options = CompileOptions {
        formats: vec![RenderFormat::Svg, RenderFormat::Midi],
        point_and_click: true,
    };
    let checked = library
        .check(
            &engine,
            CheckRequest {
                expect: Some(&expect),
                reference: None,
                document_id: doc.document_id,
                edit_id: Some(edit.edit_id),
                expected_source_hash: &doc.source_hash,
                options: &options,
            },
            &RunContext::default(),
        )
        .unwrap();
    let result: CheckResult = serde_json::from_value(checked.job.result.unwrap()).unwrap();
    assert_eq!(result.verification.status, VerificationStatus::Failed);
    assert!(
        library
            .commit(CommitRequest {
                edit_id: edit.edit_id,
                base_version_id: edit.base_version_id,
                expected_source_hash: &doc.source_hash,
                summary: "wrong octave"
            })
            .is_err()
    );
    let page = library
        .read_source(&ReadSourceArgs {
            document_id: doc.document_id,
            expected_source_hash: doc.source_hash.clone(),
            start: Some(SourceReadStart::Start),
            max_lines: None,
            max_bytes: None,
            include_line_spans: false,
        })
        .unwrap();
    assert_eq!(
        page.content,
        source.replace("2.26.0", engine.lilypond_version())
    );
    let source = page.content.as_str();
    let original_notes = "c4 d e f | g4 a b c'";
    let start = source.find(original_notes).unwrap();
    let span = ossia_score::SourceMap::new(source)
        .span(start, start + original_notes.len())
        .unwrap();
    let original_job = imported.job.unwrap().job_id;
    let original_svg_path = work.path().join("original.svg");
    let original_svg = library
        .output(
            &engine,
            &OutputArgs {
                source: OutputSource::Job {
                    job_id: original_job,
                },
                format: OutputFormat::Svg,
                pages: None,
                width: None,
                pdf_password: None,
                pdf_outline: None,
                png_quality: None,
                png_transparent: None,
                output_path: Some(original_svg_path.to_string_lossy().into_owned()),
                output_directory: None,
                crop: None,
                padding_staff_spaces: None,
                expand_repeats: None,
                omit_unpaired_slurs: None,
                reverb: None,
                audio_range: None,
                include_annotations: None,
                include_history: None,
                include_drawing: None,
                wait_ms: None,
            },
            &original_svg_path,
            &RunContext::default(),
        )
        .unwrap();
    let written = library
        .write_source(&WriteSourceArgs {
            edit_id: edit.edit_id,
            expected_source_hash: doc.source_hash.clone(),
            change: SourceWriteChange::Edit {
                edits: vec![SourceEdit {
                    span,
                    expected_text: original_notes.into(),
                    replacement: "c'4 d' e' f' | g'4 a' b' c''".into(),
                }],
            },
            preview: true,
        })
        .unwrap();
    let hash = written.source_hash;
    let output_dir = tempfile::tempdir().unwrap();
    let checked = library
        .check(
            &engine,
            CheckRequest {
                expect: Some(&expect),
                reference: None,
                document_id: doc.document_id,
                edit_id: Some(edit.edit_id),
                expected_source_hash: &hash,
                options: &options,
            },
            &RunContext::default(),
        )
        .unwrap();
    for format in [
        OutputFormat::Svg,
        OutputFormat::Midi,
        OutputFormat::Pdf,
        OutputFormat::Png,
        OutputFormat::Wav,
    ] {
        let path = output_dir.path().join(format!("new-{format:?}"));
        let artifact = library
            .output(
                &engine,
                &OutputArgs {
                    source: OutputSource::Job {
                        job_id: checked.job.job_id,
                    },
                    format,
                    pages: None,
                    width: None,
                    pdf_password: None,
                    pdf_outline: None,
                    png_quality: None,
                    png_transparent: None,
                    output_path: Some(path.to_string_lossy().into_owned()),
                    output_directory: None,
                    crop: None,
                    padding_staff_spaces: None,
                    expand_repeats: None,
                    omit_unpaired_slurs: None,
                    reverb: None,
                    audio_range: None,
                    include_annotations: None,
                    include_history: None,
                    include_drawing: None,
                    wait_ms: None,
                },
                &path,
                &RunContext::default(),
            )
            .unwrap();
        assert!(Path::new(&artifact.path).is_file());
        assert_eq!(artifact.source_hash, hash);
        if matches!(format, OutputFormat::Pdf | OutputFormat::Svg) {
            let bytes = fs::read(&artifact.path).unwrap();
            assert!(!bytes.windows(9).any(|window| window == b"textedit:"));
        }
        if format == OutputFormat::Png {
            let bytes = fs::read(&artifact.path).unwrap();
            assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
            assert_eq!(u32::from_be_bytes(bytes[16..20].try_into().unwrap()), 1600);
        }
        if format == OutputFormat::Wav {
            let bytes = fs::read(&artifact.path).unwrap();
            assert!(bytes.starts_with(b"RIFF"));
            assert_eq!(&bytes[8..12], b"WAVE");
            assert_eq!(artifact.media_type, "audio/wav");
        }
    }
    for format in [OutputFormat::Midi, OutputFormat::Wav] {
        let path = output_dir.path().join(format!("range-{format:?}"));
        let artifact = library
            .output(
                &engine,
                &OutputArgs {
                    source: OutputSource::Job {
                        job_id: checked.job.job_id,
                    },
                    format,
                    pages: None,
                    width: None,
                    pdf_password: None,
                    pdf_outline: None,
                    png_quality: None,
                    png_transparent: None,
                    output_path: Some(path.to_string_lossy().into_owned()),
                    output_directory: None,
                    crop: None,
                    padding_staff_spaces: None,
                    expand_repeats: None,
                    omit_unpaired_slurs: None,
                    reverb: None,
                    audio_range: Some(MeasureRange { start: 1, end: 1 }),
                    include_annotations: None,
                    include_history: None,
                    include_drawing: None,
                    wait_ms: None,
                },
                &path,
                &RunContext::default(),
            )
            .unwrap();
        let bytes = fs::read(&artifact.path).unwrap();
        match format {
            OutputFormat::Midi => {
                let midi = ossia_score::parse_midi(&bytes).unwrap();
                assert!(midi.tracks.iter().any(|track| !track.notes.is_empty()));
            }
            OutputFormat::Wav => {
                assert!(bytes.starts_with(b"RIFF"));
                assert_eq!(&bytes[8..12], b"WAVE");
            }
            _ => unreachable!(),
        }
    }
    let first_crop = library
        .crop_output(
            &engine,
            &OutputArgs {
                source: OutputSource::Job {
                    job_id: checked.job.job_id,
                },
                format: OutputFormat::Png,
                pages: None,
                width: Some(1200),
                pdf_password: None,
                pdf_outline: None,
                png_quality: None,
                png_transparent: None,
                output_path: None,
                output_directory: None,
                crop: Some(OutputCrop::Measures {
                    range: MeasureRange { start: 1, end: 2 },
                    staff: None,
                }),
                padding_staff_spaces: Some(2.0),
                expand_repeats: None,
                omit_unpaired_slurs: None,
                reverb: None,
                audio_range: None,
                include_annotations: None,
                include_history: None,
                include_drawing: None,
                wait_ms: None,
            },
            output_dir.path(),
            "first-crop",
            &RunContext::default(),
        )
        .unwrap();
    assert_eq!(first_crop.files.len(), 1);
    assert_eq!(first_crop.files[0].page, 1);
    let first_png = fs::read(&first_crop.files[0].path).unwrap();
    assert_eq!(&first_png[..8], b"\x89PNG\r\n\x1a\n");
    let png_width = u32::from_be_bytes(first_png[16..20].try_into().unwrap());
    let png_height = u32::from_be_bytes(first_png[20..24].try_into().unwrap());
    let bounds = &first_crop.files[0].bounds;
    let expected_height =
        f64::from(png_width) * (bounds.y1 - bounds.y0).ceil() / (bounds.x1 - bounds.x0).ceil();
    assert_eq!(png_width, 1200);
    assert!(
        (f64::from(png_height) - expected_height).abs() <= 1.0,
        "PNG height {png_height}, expected {expected_height}, bounds {bounds:?}"
    );
    let first_sha = first_crop.files[0].sha256.clone();
    let second_crop = library
        .crop_output(
            &engine,
            &OutputArgs {
                source: OutputSource::Job {
                    job_id: checked.job.job_id,
                },
                format: OutputFormat::Png,
                pages: None,
                width: Some(1200),
                pdf_password: None,
                pdf_outline: None,
                png_quality: None,
                png_transparent: None,
                output_path: None,
                output_directory: None,
                crop: Some(OutputCrop::Measures {
                    range: MeasureRange { start: 1, end: 2 },
                    staff: None,
                }),
                padding_staff_spaces: Some(2.0),
                expand_repeats: None,
                omit_unpaired_slurs: None,
                reverb: None,
                audio_range: None,
                include_annotations: None,
                include_history: None,
                include_drawing: None,
                wait_ms: None,
            },
            output_dir.path(),
            "second-crop",
            &RunContext::default(),
        )
        .unwrap();
    assert_eq!(second_crop.files[0].sha256, first_sha);
    let old_svg_path = work.path().join("old.svg");
    let old_svg = library
        .output(
            &engine,
            &OutputArgs {
                source: OutputSource::Job {
                    job_id: original_job,
                },
                format: OutputFormat::Svg,
                pages: None,
                width: None,
                pdf_password: None,
                pdf_outline: None,
                png_quality: None,
                png_transparent: None,
                output_path: Some(old_svg_path.to_string_lossy().into_owned()),
                output_directory: None,
                crop: None,
                padding_staff_spaces: None,
                expand_repeats: None,
                omit_unpaired_slurs: None,
                reverb: None,
                audio_range: None,
                include_annotations: None,
                include_history: None,
                include_drawing: None,
                wait_ms: None,
            },
            &old_svg_path,
            &RunContext::default(),
        )
        .unwrap();
    assert_eq!(old_svg.sha256, original_svg.sha256);
    assert_ne!(old_svg.source_hash, hash);
    let invalid_path = work.path().join("invalid.png");
    assert!(
        library
            .output(
                &engine,
                &OutputArgs {
                    source: OutputSource::Job {
                        job_id: checked.job.job_id,
                    },
                    format: OutputFormat::Png,
                    pages: None,
                    width: Some(4097),
                    pdf_password: None,
                    pdf_outline: None,
                    png_quality: None,
                    png_transparent: None,
                    output_path: Some(invalid_path.to_string_lossy().into_owned()),
                    output_directory: None,
                    crop: None,
                    padding_staff_spaces: None,
                    expand_repeats: None,
                    omit_unpaired_slurs: None,
                    reverb: None,
                    audio_range: None,
                    include_annotations: None,
                    include_history: None,
                    include_drawing: None,
                    wait_ms: None,
                },
                &invalid_path,
                &RunContext::default()
            )
            .is_err()
    );
    let result: CheckResult = serde_json::from_value(checked.job.result.unwrap()).unwrap();
    assert_eq!(
        result.verification.status,
        VerificationStatus::Passed,
        "{result:?}"
    );
    library
        .commit(CommitRequest {
            edit_id: edit.edit_id,
            base_version_id: edit.base_version_id,
            expected_source_hash: &hash,
            summary: "verified scale",
        })
        .unwrap();
}
