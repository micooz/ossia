use super::*;

type Note = (u8, u64, u64, u16);

fn notes(bytes: &[u8]) -> Vec<Note> {
    let midi = ossia_score::parse_midi(bytes).unwrap();
    let ossia_score::MidiDivision::Ppqn { ticks_per_quarter } = midi.division else {
        panic!("expected metrical MIDI");
    };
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

async fn completed(
    executable: &Path,
    home: &Path,
    engine: &Path,
    endpoint: &str,
    operation: &str,
    args: Value,
) -> Job {
    let (code, value) = cli(executable, home, engine, operation, Some(args)).await;
    assert_eq!(code, 0, "{operation}: {value}");
    let initial: Job = serde_json::from_value(value).unwrap();
    let result = ipc_job(endpoint, initial.job_id).await;
    assert_eq!(result.state, JobState::Done, "{operation}: {result:?}");
    result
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
            include_bytes!("fixtures/two-instruments.mid"),
            "18e430292e00197b747eb740c8579af336e485a217fb15389f9f924fdd39ac29",
            3,
        ),
    ];
    for (name, bytes, expected_hash, count) in fixtures {
        assert_eq!(ContentHash::of(bytes).to_string(), expected_hash);
        let input = work.path().join(format!("{name}.mid"));
        std::fs::write(&input, bytes).unwrap();
        let mut args = json!({"path":input,"midiNotation":{"engine":"ossia","beatSource":"midi"},"waitMs":30000});
        let mut imported = completed(
            &executable,
            &home,
            &engine,
            &discovery.endpoint,
            "import",
            args.clone(),
        )
        .await;
        let report = &imported.result.as_ref().unwrap()["report"];
        assert!(report["playbackError"].is_null(), "{name}: {report}");
        if report["status"] == "needs-confirmation" {
            args["confirmation"] = report["confirmation"].clone();
            imported = completed(
                &executable,
                &home,
                &engine,
                &discovery.endpoint,
                "import",
                args,
            )
            .await;
        }
        let result = imported.result.unwrap();
        let version = result["document"]["headVersionId"]
            .as_str()
            .expect("imported score");
        for format in ["ly", "pdf", "midi"] {
            let output = work.path().join(format!("{name}.{format}"));
            completed(&executable, &home, &engine, &discovery.endpoint, "output", json!({
                "source":{"kind":"version","versionId":version},"format":format,"outputPath":output,"waitMs":30000
            })).await;
            let data = std::fs::read(output).unwrap();
            match format {
                "pdf" => assert!(data.starts_with(b"%PDF-")),
                "ly" => assert!(!String::from_utf8(data).unwrap().trim().is_empty()),
                "midi" => {
                    let reference = notes(bytes);
                    let actual = notes(&data);
                    assert_eq!(reference.len(), count, "{name}: reference");
                    assert_eq!(actual.len(), count, "{name}: playback");
                    assert_eq!(
                        matches(&reference, &actual),
                        count,
                        "{name}: playback events; reference={reference:?}, actual={actual:?}"
                    );
                }
                _ => unreachable!(),
            }
        }
    }
    ipc::call(&discovery.endpoint, "stop", json!({}))
        .await
        .unwrap();
}
