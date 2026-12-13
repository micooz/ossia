use super::*;

type Note = (u8, u64, u64, u16);

fn metrical_midi(bytes: &[u8]) -> (ossia_score::MidiFile, u16) {
    let midi = ossia_score::parse_midi(bytes).unwrap();
    let ossia_score::MidiDivision::Ppqn { ticks_per_quarter } = midi.division else {
        panic!("expected metrical MIDI");
    };
    (midi, ticks_per_quarter)
}

fn notes(bytes: &[u8]) -> Vec<Note> {
    let (midi, ticks_per_quarter) = metrical_midi(bytes);
    midi.tracks
        .iter()
        .flat_map(|track| &track.notes)
        .filter_map(|note| {
            note.duration
                .filter(|duration| *duration > 0)
                .map(|duration| (note.note, note.time, duration, ticks_per_quarter))
        })
        .collect()
}

fn matches(reference: &[Note], output: &[Note]) -> usize {
    fn assign(
        index: usize,
        reference: &[Note],
        output: &[Note],
        seen: &mut [bool],
        paired: &mut [Option<usize>],
    ) -> bool {
        let (pitch, onset, duration, beat) = reference[index];
        for (i, &(actual_pitch, actual_onset, actual_duration, actual_beat)) in
            output.iter().enumerate()
        {
            let denominator = u128::from(beat) * u128::from(actual_beat);
            let onset_diff = (u128::from(onset) * u128::from(actual_beat))
                .abs_diff(u128::from(actual_onset) * u128::from(beat));
            let duration_diff = (u128::from(duration) * u128::from(actual_beat))
                .abs_diff(u128::from(actual_duration) * u128::from(beat));
            if seen[i]
                || pitch != actual_pitch
                || onset_diff * 32 > denominator
                || (duration_diff * 32 > denominator
                    && duration_diff * 5 > u128::from(duration) * u128::from(actual_beat))
            {
                continue;
            }
            seen[i] = true;
            if paired[i].is_none() || assign(paired[i].unwrap(), reference, output, seen, paired) {
                paired[i] = Some(index);
                return true;
            }
        }
        false
    }
    let mut paired = vec![None; output.len()];
    (0..reference.len())
        .filter(|&index| {
            assign(
                index,
                reference,
                output,
                &mut vec![false; output.len()],
                &mut paired,
            )
        })
        .count()
}

#[test]
fn event_matching_uses_strict_tolerances_and_one_to_one_assignment() {
    let reference = [(60, 0, 480, 480)];
    assert_eq!(matches(&reference, &[(60, 15, 576, 480)]), 1);
    assert_eq!(matches(&reference, &[(60, 16, 576, 480)]), 0);
    assert_eq!(matches(&reference, &[(60, 15, 577, 480)]), 0);
    assert_eq!(matches(&[reference[0], reference[0]], &reference), 1);
}

fn assert_kit_playback(name: &str, input: &[u8], output: &[u8], keep_piano: bool) {
    let (reference, input_ppqn) = metrical_midi(input);
    let (actual, output_ppqn) = metrical_midi(output);
    // Cross-multiply PPQN for exact onset equality. Keep simultaneous hits
    // and duplicates, ignoring the synthetic note-off gates of drum samples.
    let attacks = |midi: &ossia_score::MidiFile, scale: u16, drums: bool| {
        let mut hits: Vec<_> = midi
            .tracks
            .iter()
            .flat_map(|track| &track.notes)
            .filter(|note| is_percussion_channel(note.channel) == drums)
            .map(|note| (u128::from(note.time) * u128::from(scale), note.note))
            .collect();
        hits.sort_unstable();
        hits
    };
    assert_eq!(
        attacks(&actual, input_ppqn, true),
        attacks(&reference, output_ppqn, true),
        "{name}: GM channel 10"
    );
    let piano = if keep_piano {
        attacks(&reference, output_ppqn, false)
    } else {
        Vec::new()
    };
    assert_eq!(attacks(&actual, input_ppqn, false), piano, "{name}: piano");
}

struct PartImport {
    converter: MusicXmlConverter,
    selection: PartSelection,
    note_count: usize,
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires OSSIA_TEST_EXECUTABLE and OSSIA_TEST_LILYPOND_ROOT"]
async fn midi_import_exports_score_and_preserves_playback_events() {
    let executable = PathBuf::from(std::env::var_os("OSSIA_TEST_EXECUTABLE").unwrap());
    let engine = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let home = work.path().join("home");
    let (code, _) = cli(&executable, &home, &engine, "status", None).await;
    assert_eq!(code, 0);
    let discovery = ipc::connect(&home.canonicalize().unwrap()).await.unwrap();
    let _cleanup = Cleanup {
        endpoint: discovery.endpoint.clone(),
    };
    let round_trip = async |name: &str, bytes: &[u8], parts: Option<PartImport>| {
        let completed = async |operation: &str, args: Value| {
            let (code, value) = cli(&executable, &home, &engine, operation, Some(args)).await;
            assert_eq!(code, 0, "{name} {operation}: {value}");
            let initial: Job = serde_json::from_value(value).unwrap();
            let result = ipc_job(&discovery.endpoint, initial.job_id).await;
            assert_eq!(
                result.state,
                JobState::Done,
                "{name} {operation}: {result:?}"
            );
            result
        };
        let input = work.path().join(format!("{name}.mid"));
        std::fs::write(&input, bytes).unwrap();
        let mut args = json!({
            "path": input,
            "midiNotation": {"engine": "ossia", "beatSource": "midi"},
            "waitMs": 30000
        });
        if let Some(options) = &parts {
            args["musicxmlConverter"] = json!(options.converter);
            args["midiNotation"]["partSelection"] = json!(options.selection);
            args["expect"] = json!({"noteCount": options.note_count});
        }
        let mut imported = completed("import", args.clone()).await;
        let report = &imported.result.as_ref().unwrap()["report"];
        if parts.is_none() {
            assert_eq!(report["musicxmlConverter"], "ossia", "{name}");
        }
        assert!(report["playbackError"].is_null(), "{name}: {report}");
        if report["status"] == "needs-confirmation" {
            args["confirmation"] = report["confirmation"].clone();
            imported = completed("import", args).await;
        }
        let result = imported.result.unwrap();
        if let Some(options) = &parts {
            let report = &result["report"];
            assert_eq!(
                report["musicxmlConverter"],
                json!(options.converter),
                "{name}"
            );
            assert_eq!(
                report["midiNotation"]["partSelection"],
                json!(options.selection),
                "{name}"
            );
            assert!(report["playbackError"].is_null(), "{name}: {report}");
            assert_eq!(
                result["verification"]["status"], "passed",
                "{name}: {result}"
            );
        }
        let version = result["document"]["headVersionId"]
            .as_str()
            .expect("imported score");
        let export = async |format: &str| {
            let output = work.path().join(format!("{name}.{format}"));
            let args = json!({
                "source": {"kind": "version", "versionId": version},
                "format": format,
                "outputPath": output,
                "waitMs": 30000
            });
            completed("output", args).await;
            std::fs::read(output).unwrap()
        };
        let source = String::from_utf8(export("ly").await).unwrap();
        assert!(!source.trim().is_empty(), "{name}");
        let pdf = export("pdf").await;
        assert!(pdf.starts_with(b"%PDF-"), "{name}");
        if parts.is_some() {
            let doc = lopdf::Document::load_mem(&pdf).unwrap();
            let pages = doc.get_pages();
            assert_eq!(pages.len(), 1, "{name}");
            assert!(!doc.get_page_content(pages[&1]).is_empty(), "{name}");
        }
        let playback = export("midi").await;
        if let Some(options) = parts {
            let path = work.path().join(format!("{name}.midi"));
            let (code, page) = cli(
                &executable,
                &home,
                &engine,
                "midi-notes",
                Some(json!({"path": path})),
            )
            .await;
            assert_eq!(code, 0, "{name}: {page}");
            let notes = page["notes"].as_array().unwrap();
            assert_eq!(notes.len(), options.note_count, "{name}");
            for note in notes {
                if note["channel"] == GM_PERCUSSION_CHANNEL {
                    assert_eq!(note["family"], "percussion", "{name}: {note}");
                    let key = serde_json::from_value(note["pitch"].clone()).unwrap();
                    let sound = DrumSound::from_midi(key).unwrap();
                    assert_eq!(note["unpitched"]["id"], sound.lily(), "{name}: {note}");
                    assert_eq!(note["unpitched"]["name"], sound.name(), "{name}: {note}");
                    assert_eq!(
                        note["unpitched"]["nameZh"],
                        sound.name_zh(),
                        "{name}: {note}"
                    );
                } else {
                    assert!(note["unpitched"].is_null(), "{name}: {note}");
                    let family = match note["program"].as_u64().unwrap_or(0) {
                        0 => "piano",
                        73 => "pipe",
                        _ => panic!("{name}: unexpected program in {note}"),
                    };
                    assert_eq!(note["family"], family, "{name}: {note}");
                }
            }
        }
        (source, playback)
    };

    let ensemble = include_bytes!("fixtures/two-instruments.mid");
    let fixtures: [(&str, &[u8], &str, usize); 3] = [
        (
            "piano",
            include_bytes!("fixtures/piano-grid.mid"),
            "e266e2e4797dca4c3154e234492f3a15f770de6af56c91a5723a53aeb6c39f42",
            4,
        ),
        (
            "flute",
            include_bytes!("fixtures/flute-grid.mid"),
            "f9ff42bb0de099df1e37f09d7a162f9d065ab37e7b486e33860323490102625d",
            3,
        ),
        (
            "ensemble",
            ensemble,
            "18e430292e00197b747eb740c8579af336e485a217fb15389f9f924fdd39ac29",
            3,
        ),
    ];
    for (name, bytes, expected_hash, count) in fixtures {
        assert_eq!(ContentHash::of(bytes).to_string(), expected_hash);
        let (_, playback) = round_trip(name, bytes, None).await;
        let reference = notes(bytes);
        let actual = notes(&playback);
        assert_eq!(reference.len(), count, "{name}: reference");
        assert_eq!(actual.len(), count, "{name}: playback");
        assert_eq!(
            matches(&reference, &actual),
            count,
            "{name}: playback events; reference={reference:?}, actual={actual:?}"
        );
    }

    let converters = [MusicXmlConverter::LilyPond, MusicXmlConverter::Ossia];
    // The piano and flute both start on C4. Excluding the piano must leave
    // the flute's quarter notes and program, even if its channel is reassigned.
    for converter in converters {
        let case = format!("ensemble-flute-{converter:?}");
        let options = PartImport {
            converter,
            selection: serde_json::from_value(json!({
                "include": {"families": ["piano", "pipe"]},
                "exclude": {"tracks": [1], "channels": [0, 1], "programs": [0]}
            }))
            .unwrap(),
            note_count: 2,
        };
        let (source, playback) = round_trip(&case, ensemble, Some(options)).await;
        let index = ossia_score::build_index(&source);
        assert_eq!(index.staves.len(), 1, "{case}: {source}");
        assert_eq!(
            index.staves[0].kind,
            ossia_score::StaffKind::Notation,
            "{case}"
        );
        let actual = notes(&playback);
        assert_eq!(actual.len(), 2, "{case}");
        assert_eq!(
            matches(&[(60, 0, 1, 1), (62, 1, 1, 1)], &actual),
            2,
            "{case}: {actual:?}"
        );
        let (midi, _) = metrical_midi(&playback);
        for note in midi.tracks.iter().flat_map(|track| &track.notes) {
            assert!(!is_percussion_channel(note.channel), "{case}");
            assert_eq!(
                ossia_score::midi_program_at(&midi, note.channel, note.time),
                Some(73),
                "{case}"
            );
        }
    }

    // Format 0 has a 12-hit rock groove. Format 1 splits hands and feet across
    // tracks, starting an eighth late with a kick and a piano bass note on key 36.
    let kits: [(&str, &[u8], &str, usize, usize); 2] = [
        (
            "drums-grid",
            include_bytes!("fixtures/drums-grid.mid"),
            "dcf2a619df1901bccf2927d4c859903d7d7c73a11ef7235fc6b2153348e3e4f5",
            12,
            0,
        ),
        (
            "piano-drums",
            include_bytes!("fixtures/piano-drums.mid"),
            "1c2b739d327e1a84248bdea300a2fcd8b6f4652af2a8ae017580e04e21febb7c",
            13,
            4,
        ),
    ];
    for (name, bytes, expected_hash, hits, piano) in kits {
        assert_eq!(ContentHash::of(bytes).to_string(), expected_hash);
        for converter in converters {
            for selection in [PartSelection::All, PartSelection::Drums] {
                let case = format!("{name}-{converter:?}-{selection:?}");
                let keep_piano = selection == PartSelection::All && piano > 0;
                let options = PartImport {
                    converter,
                    selection,
                    note_count: hits + if keep_piano { piano } else { 0 },
                };
                let (source, playback) = round_trip(&case, bytes, Some(options)).await;
                let index = ossia_score::build_index(&source);
                assert_eq!(index.measure_count(), Ok(1), "{case}: {source}");
                let staves = |kind| {
                    index
                        .staves
                        .iter()
                        .filter(|staff| staff.kind == kind)
                        .count()
                };
                assert_eq!(
                    staves(ossia_score::StaffKind::Percussion),
                    1,
                    "{case}: {source}"
                );
                assert_eq!(
                    staves(ossia_score::StaffKind::Notation),
                    if keep_piano { 2 } else { 0 },
                    "{case}: {source}"
                );
                assert_kit_playback(&case, bytes, &playback, keep_piano);
            }
        }
    }
    ipc::call(&discovery.endpoint, "stop", json!({}))
        .await
        .unwrap();
}
