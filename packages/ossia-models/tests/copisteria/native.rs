use ossia_models::copisteria::{
    assign_staff, bar_events, box_staves, build_box_systems, correct_system_links, decode_rhythm,
    decode_system_links, fill_box_gaps, find_staves, ink_mask, ink_run, interpret_context,
    merge_detections, objectness_peaks, page_features, prepare_gray, read_context, snap_box_bars,
    system_link_probabilities, unframe_page, Array, BarState, Detection, Detector, EventKind,
    Evidence, EvidenceInput, ModelMetadata, RhythmEvent, SymbolDetector,
};
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_FIXTURES").expect("fixture path")).join(name)
}

#[test]
fn page_preparation_matches_reference_lanczos_samples() {
    let page = prepare_gray(&[0, 50, 220, 255, 100, 20], 3, 2, 32).unwrap();
    assert_eq!((page.width, page.height), (32, 32));
    let indices = [0, 1, 10, 15, 16, 20, 31, 32, 100, 320, 640, 672, 700, 1023];
    let expected = [0, 0, 0, 24, 50, 163, 255, 0, 0, 36, 204, 219, 48, 0];
    for (index, value) in indices.into_iter().zip(expected) {
        assert_eq!((page.pixels[index] * 255.0).round() as u8, value);
    }
}

#[test]
#[ignore = "requires the generated ink-layout reference"]
fn ink_shading_cleanup_matches_reference() {
    let directory = fixture("ink-synthetic");
    let source = std::fs::read(directory.join("gray.bin")).unwrap();
    let reference = std::fs::read(directory.join("clean.bin")).unwrap();
    let unframed = unframe_page(&source, 1157, 1637).unwrap();
    let actual = ossia_models::copisteria::clean_page(&unframed, 1157, 1637).unwrap();
    assert_eq!(actual.len(), reference.len());
    let mismatch = actual
        .iter()
        .zip(&reference)
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(mismatch, 0, "cleaned page pixels differ");
}

#[test]
fn local_maxima_are_sorted_and_ties_are_stable() {
    let map = Array {
        shape: vec![1, 1, 3, 4],
        values: vec![
            2.0, 0.0, -10.0, 1.0, 0.0, 0.0, -10.0, 0.0, 2.0, 0.0, -10.0, 1.0,
        ],
    };
    assert_eq!(
        objectness_peaks(&map, 3, 0.6).unwrap(),
        [(0, 0), (2, 0), (0, 3)]
    );
    assert!(objectness_peaks(&map, 3, f32::NAN).is_err());
}

#[test]
fn rhythm_matches_copisteria_reference_cases() {
    let reference: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/rhythm.json")).unwrap();
    for case in reference.as_array().unwrap() {
        let inputs = case["inputs"].as_array().unwrap();
        let samples = case["events"].as_array().unwrap();
        let array = |value: &serde_json::Value| {
            value
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect()
        };
        let mut events: Vec<RhythmEvent> = inputs
            .iter()
            .map(|v| RhythmEvent {
                note_type: v["typ"].as_str().unwrap().into(),
                dots: v["dots"].as_u64().unwrap() as u8,
                tuplet: v["tup"].as_str().unwrap().into(),
                beat_probabilities: array(&v["dist"]["beat"]),
                fraction_probabilities: array(&v["dist"]["frac"]),
                tuplet_probabilities: Some(array(&v["dist"]["tup"])),
                onset: None,
                onset_probability: 0.0,
            })
            .collect();
        let score = decode_rhythm(
            &mut events,
            case["strict"].as_bool().unwrap(),
            Some(case["len"].as_u64().unwrap() as usize * 48),
        )
        .unwrap()
        .unwrap();
        assert!((score - case["score"].as_f64().unwrap()).abs() < 1e-9);
        for (actual, expected) in events.iter().zip(samples) {
            assert_eq!(actual.onset, expected["onset"].as_f64());
            assert_eq!(actual.tuplet, expected["tup"].as_str().unwrap());
        }
    }
}

#[test]
#[ignore = "requires the pinned Copisteria ONNX models"]
fn detector_runs_on_cpu_and_validates_candidates() {
    let path = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").expect("model path"));
    let mut detector = Detector::load(&path).unwrap();
    let page = vec![1.0; 640 * 512];
    let features = detector.features(&page, 512, 640).unwrap();
    assert_eq!(features.features.shape, [1, 192, 160, 128]);
    let output = detector.verify(&features, &[10, 30], &[20, 40]).unwrap();
    assert_eq!(output.classes.shape, [1, 2, 271]);
    assert_eq!(output.attributes.shape, [1, 2, 71]);
    assert!(detector.verify(&features, &[160], &[0]).is_err());
    assert!(detector.features(&page, 511, 640).is_err());
}

#[test]
#[ignore = "requires the pinned Copisteria ONNX models"]
fn detected_staff_matches_reference_onnx_runner() {
    let path = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").expect("model path"));
    let mut detector = SymbolDetector::load(&path).unwrap();
    let mut page = vec![1.0; 640 * 512];
    for y in [100, 110, 120, 130, 140] {
        for x in 40..470 {
            page[y * 512 + x] = 0.0;
        }
    }
    let found = detector.detect(&page, 512, 640, 1.0).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].class_id, 132);
    assert!((found[0].score - 0.610).abs() < 0.002);
    for (actual, reference) in found[0].bounds.iter().zip([50.3, 101.0, 458.6, 138.8]) {
        assert!((actual - reference).abs() < 0.15);
    }
}

#[test]
#[ignore = "requires the pinned models and the prepared real-page reference"]
fn real_page_detections_match_reference_runner() {
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").expect("model path"));
    let data = std::fs::read(fixture("copista-page-f32.bin")).unwrap();
    let reference: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture("copista-page-ref.json")).unwrap()).unwrap();
    let pixels: Vec<f32> = data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|v| f32::from_le_bytes(*v))
        .collect();
    let width = reference["width"].as_u64().unwrap() as usize;
    let height = reference["height"].as_u64().unwrap() as usize;
    let scale = reference["scale"].as_f64().unwrap();
    let gray = std::fs::read(fixture("copista-page-gray.bin")).unwrap();
    let ref_unframed = std::fs::read(fixture("copista-page-unframed.bin")).unwrap();
    assert_eq!(unframe_page(&gray, 593, 792).unwrap(), ref_unframed);
    let ref_mask = std::fs::read(fixture("copista-page-mask.bin")).unwrap();
    let mask = ink_mask(&gray, 593, 792).unwrap();
    assert_eq!(mask.data, ref_mask);
    let ref_runs: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture("copista-inkrun.json")).unwrap()).unwrap();
    for row in ref_runs.as_array().unwrap() {
        let v = row.as_array().unwrap();
        assert!(
            (ink_run(
                &mask,
                v[0].as_f64().unwrap(),
                v[1].as_f64().unwrap(),
                v[2].as_f64().unwrap(),
                2
            ) - v[3].as_f64().unwrap())
            .abs()
                < 1e-8
        );
    }
    let expected_staves: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture("copista-staves-ref.json")).unwrap())
            .unwrap();
    let staves = find_staves(&gray, 593, 792).unwrap();
    let reference_lines = expected_staves["lines"].as_array().unwrap();
    assert_eq!(staves.lines.len(), reference_lines.len());
    for (line, expected) in staves.lines.iter().zip(reference_lines) {
        assert!((line.y - expected["y"].as_f64().unwrap()).abs() < 1e-8);
        assert_eq!(line.x0, expected["x0"].as_u64().unwrap() as usize);
        assert_eq!(line.x1, expected["x1"].as_u64().unwrap() as usize);
    }
    let expected_groups = expected_staves["staves"].as_array().unwrap();
    assert_eq!(staves.staves.len(), expected_groups.len());
    for (staff, expected) in staves.staves.iter().zip(expected_groups) {
        assert!((staff.top - expected["top"].as_f64().unwrap()).abs() < 1e-8);
        assert!((staff.bottom - expected["bottom"].as_f64().unwrap()).abs() < 1e-8);
    }
    let prepared = prepare_gray(&gray, 593, 792, 2048).unwrap();
    assert_eq!((prepared.width, prepared.height), (width, height));
    assert_eq!(prepared.pixels, pixels);
    let actual = SymbolDetector::load(&models)
        .unwrap()
        .detect(&pixels, width, height, scale)
        .unwrap();
    assert_detections_match(&actual, reference["detections"].as_array().unwrap());
    let adaptive: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture("copista-page-adaptive.json")).unwrap())
            .unwrap();
    let (detected, size) = SymbolDetector::load(&models)
        .unwrap()
        .detect_page(&gray, 593, 792)
        .unwrap();
    assert_eq!(size, adaptive["imgsz"].as_u64().unwrap() as usize);
    assert_detections_match(&detected, adaptive["detections"].as_array().unwrap());
    let meta = ModelMetadata::load(&models).unwrap();
    let mut merged = merge_detections(&detected, &meta).unwrap();
    let expected_merge: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture("copista-page-merge.json")).unwrap())
            .unwrap();
    let expected_merge = expected_merge.as_array().unwrap();
    assert_eq!(merged.len(), expected_merge.len());
    let mut used = vec![false; expected_merge.len()];
    let mut mapping = Vec::new();
    for item in &merged {
        let found = expected_merge
            .iter()
            .enumerate()
            .position(|(i, e)| {
                !used[i]
                    && Some(e["cls"].as_str().unwrap()) == meta.class(item.class_id)
                    && (item.probability - e["p"].as_f64().unwrap()).abs() < 0.002
                    && item
                        .bounds
                        .iter()
                        .zip(e["box"].as_array().unwrap())
                        .all(|(a, b)| (a - b.as_f64().unwrap()).abs() < 0.15)
            })
            .unwrap_or_else(|| panic!("unmatched merged symbol {item:?}"));
        used[found] = true;
        mapping.push(found);
        assert_eq!(
            serde_json::to_value(&item.attributes).unwrap(),
            expected_merge[found]["attrs"]
        );
    }
    let box_expected: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture("copista-box-staves.json")).unwrap())
            .unwrap();
    let mut actual_staves = box_staves(&merged, &meta).unwrap();
    let expected_staves = box_expected.as_array().unwrap();
    assert_eq!(actual_staves.len(), expected_staves.len());
    for (staff, expected) in actual_staves.iter().zip(expected_staves) {
        for (actual, key) in [
            (staff.top, "y0"),
            (staff.bottom, "y1"),
            (staff.left, "x0"),
            (staff.right, "x1"),
            (staff.spacing, "sp"),
        ] {
            assert!(
                (actual - expected[key].as_f64().unwrap()).abs() < 0.16,
                "staff {key}"
            );
        }
        let expected_bars = expected["bars"].as_array().unwrap();
        assert_eq!(staff.bars.len(), expected_bars.len());
        for (index, expected_bar) in staff.bars.iter().zip(expected_bars) {
            let e = &expected_merge[expected_bar.as_u64().unwrap() as usize]["box"];
            for (actual, expected) in merged[*index].bounds.iter().zip(e.as_array().unwrap()) {
                assert!((actual - expected.as_f64().unwrap()).abs() < 0.16);
            }
        }
    }
    assign_staff(&mut merged, &actual_staves, &meta).unwrap();
    let assignment: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture("copista-assignment.json")).unwrap())
            .unwrap();
    let assignment = assignment.as_array().unwrap();
    for (symbol, index) in merged.iter().zip(mapping.iter().copied()) {
        let expected = &assignment[index];
        let staff = expected["staff"].as_i64().unwrap();
        let bar = expected["bar"].as_i64().unwrap();
        assert_eq!(
            symbol.staff.map(|n| n as i64).unwrap_or(-1),
            staff,
            "{:?}",
            symbol.bounds
        );
        assert_eq!(
            symbol.bar.map(|n| n as i64).unwrap_or(-1),
            bar,
            "{:?}",
            symbol.bounds
        );
    }
    fill_box_gaps(&mut merged, &mut actual_staves, &meta).unwrap();
    snap_box_bars(&mut merged, &mut actual_staves, &meta).unwrap();
    let expected_gaps: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture("copista-gap-reference.json")).unwrap())
            .unwrap();
    assert_eq!(
        merged.len(),
        expected_gaps["symbols"].as_u64().unwrap() as usize
    );
    for (staff, expected) in actual_staves
        .iter()
        .zip(expected_gaps["staves"].as_array().unwrap())
    {
        let bars = expected["bars"].as_array().unwrap();
        assert_eq!(staff.bars.len(), bars.len());
        for (index, expected) in staff.bars.iter().zip(bars) {
            let actual = &merged[*index];
            assert_eq!(actual.synthetic, expected["synthetic"].as_bool().unwrap());
            for (a, b) in actual
                .bounds
                .iter()
                .zip(expected["box"].as_array().unwrap())
            {
                assert!((a - b.as_f64().unwrap()).abs() < 0.16);
            }
        }
    }
    let expected_links: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture("copista-links-ref.json")).unwrap()).unwrap();
    let probabilities = system_link_probabilities(&merged, &actual_staves, &meta).unwrap();
    for (actual, expected) in probabilities
        .iter()
        .zip(expected_links["probabilities"].as_array().unwrap())
    {
        assert!((actual - expected.as_f64().unwrap()).abs() < 0.002);
    }
    let mut links = decode_system_links(&probabilities).unwrap();
    assert_eq!(
        serde_json::to_value(&links).unwrap(),
        expected_links["links"]
    );
    correct_system_links(
        &mut links,
        &merged,
        &actual_staves,
        &mask,
        &ref_unframed,
        &meta,
    )
    .unwrap();
    let expected_correction: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture("copista-corrected-links.json")).unwrap())
            .unwrap();
    assert_eq!(
        serde_json::to_value(links).unwrap(),
        expected_correction["links"]
    );
    let systems =
        build_box_systems(&mut merged, &mut actual_staves, &mask, &ref_unframed, &meta).unwrap();
    let system_ref: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture("copista-systems-ref.json")).unwrap())
            .unwrap();
    let expected_systems = system_ref["systems"].as_array().unwrap();
    assert_eq!(systems.len(), expected_systems.len());
    for (system, expected) in systems.iter().zip(expected_systems) {
        assert_eq!(
            serde_json::to_value(&system.staves).unwrap(),
            expected["staves"]
        );
        assert_eq!(
            serde_json::to_value(&system.columns).unwrap(),
            expected["columns"]
        );
    }
    assert_eq!(merged.len(), system_ref["count"].as_u64().unwrap() as usize);
    for (staff, expected) in actual_staves
        .iter()
        .zip(system_ref["staves"].as_array().unwrap())
    {
        let bars = expected["bars"].as_array().unwrap();
        assert_eq!(staff.bars.len(), bars.len());
        for (index, ref_bar) in staff.bars.iter().zip(bars) {
            let actual = &merged[*index];
            assert_eq!(actual.synthetic, ref_bar["synthetic"].as_bool().unwrap());
            for (a, b) in actual.bounds.iter().zip(ref_bar["box"].as_array().unwrap()) {
                assert!((a - b.as_f64().unwrap()).abs() < 0.16);
            }
        }
    }
    assign_staff(&mut merged, &actual_staves, &meta).unwrap();
    let assigned = system_ref["assigned"].as_array().unwrap();
    for (symbol, index) in merged.iter().zip(mapping.iter().copied()) {
        let reference = &assigned[index];
        assert_eq!(
            symbol.staff.map(|v| v as i64).unwrap_or(-1),
            reference["staff"].as_i64().unwrap(),
            "staff {:?}",
            symbol.bounds
        );
        assert_eq!(
            symbol.bar.map(|v| v as i64).unwrap_or(-1),
            reference["bar"].as_i64().unwrap(),
            "bar {:?}",
            symbol.bounds
        );
    }
    let batch = page_features(&merged, &actual_staves, &systems, &meta).unwrap();
    let reference: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture("copista-features-ref.json")).unwrap())
            .unwrap();
    let items = reference["items"].as_array().unwrap();
    assert_eq!(batch.symbols.len(), items.len());
    let mut used = vec![false; items.len()];
    for (row, index) in batch.symbols.iter().copied().enumerate() {
        let symbol = &merged[index];
        let found = items
            .iter()
            .enumerate()
            .position(|(i, v)| {
                !used[i]
                    && meta.class(symbol.class_id) == v["cls"].as_str()
                    && symbol
                        .bounds
                        .iter()
                        .zip(v["box"].as_array().unwrap())
                        .all(|(a, b)| (a - b.as_f64().unwrap()).abs() < 0.16)
                    && batch.input.system[row] as i64 == reference["sys"][i].as_i64().unwrap()
                    && batch.input.column[row] as i64 == reference["col"][i].as_i64().unwrap()
            })
            .unwrap_or_else(|| panic!("unmatched token {symbol:?}"));
        used[found] = true;
        macro_rules! scalar {
            ($field:ident,$name:literal) => {
                assert!(
                    (f64::from(batch.input.$field[row])
                        - reference[$name][found].as_f64().unwrap())
                    .abs()
                        < 0.001,
                    "{} row {}",
                    $name,
                    row
                );
            };
        }
        macro_rules! array {
            ($field:ident,$name:literal,$n:expr) => {
                for j in 0..$n {
                    assert!(
                        (f64::from(batch.input.$field[row * $n + j])
                            - reference[$name][found * $n + j].as_f64().unwrap())
                        .abs()
                            < 0.001,
                        "{} row {} col {}",
                        $name,
                        row,
                        j
                    );
                }
            };
        }
        scalar!(family, "fam");
        scalar!(probability, "p");
        scalar!(staff_position, "staffpos");
        scalar!(staff_count, "nstaves");
        scalar!(position_value, "pos_v");
        scalar!(position_probability, "pos_p");
        array!(class_ids, "cls_ids", 3);
        array!(class_probabilities, "cls_p", 3);
        array!(geometry, "geo", 13);
        array!(dots, "dots_p", 4);
        array!(voice, "voice_p", 4);
        array!(grace, "grace_p", 3);
        array!(stem, "stem_p", 3);
    }
    let readings =
        read_context(&mut Evidence::load(&models).unwrap(), &batch, systems.len()).unwrap();
    assert_eq!(readings.len(), batch.symbols.len());
    assert_eq!(readings[&batch.symbols[0]]["cls"].len(), 270);
    let readings = interpret_context(&merged, &readings, &meta).unwrap();
    let expected: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture("copista-read-ref.json")).unwrap()).unwrap();
    assert_eq!(expected["ink"], false);
    let tokens = expected["tokens"].as_array().unwrap();
    assert_eq!(readings.len(), tokens.len());
    let mut used = vec![false; tokens.len()];
    for (&index, reading) in &readings {
        let symbol = &merged[index];
        let found = tokens
            .iter()
            .enumerate()
            .position(|(i, v)| {
                !used[i]
                    && meta.class(symbol.class_id) == v["cls"].as_str()
                    && symbol.staff.map(|v| v as i64).unwrap_or(-1) == v["staff"].as_i64().unwrap()
                    && symbol.bar.map(|v| v as i64).unwrap_or(-1) == v["bar"].as_i64().unwrap()
                    && symbol
                        .bounds
                        .iter()
                        .zip(v["box"].as_array().unwrap())
                        .all(|(a, b)| (a - b.as_f64().unwrap()).abs() < 0.16)
            })
            .unwrap_or_else(|| panic!("unmatched interpreted symbol {symbol:?}"));
        used[found] = true;
        let expected = &tokens[found]["reading"];
        assert!((reading.real - expected["real"]["p"].as_f64().unwrap()).abs() < 0.002);
        for (name, head) in &reading.heads {
            assert_eq!(
                head.value, expected[name]["v"],
                "head {name} symbol {index}"
            );
            assert!(
                (head.probability - expected[name]["p"].as_f64().unwrap()).abs() < 0.002,
                "head {name} symbol {index}"
            );
        }
        for (value, name) in [
            (reading.chord, "chord"),
            (reading.tie, "tie"),
            (reading.onset, "onset"),
            (reading.onset_probability, "onset_p"),
        ] {
            if let Some(v) = value {
                assert!(
                    (v - expected[name].as_f64().unwrap()).abs() < 0.002,
                    "{name} symbol {index}"
                );
            }
        }
        for (values, name) in [
            (&reading.time_probabilities, "time_p"),
            (&reading.onset_beats, "onset_beat_p"),
            (&reading.onset_fractions, "onset_frac_p"),
            (&reading.tuplets, "tup_p"),
        ] {
            if !values.is_empty() {
                let target = expected[name].as_array().unwrap();
                assert_eq!(values.len(), target.len());
                for (a, b) in values.iter().zip(target) {
                    assert!(
                        (a - b.as_f64().unwrap()).abs() < 0.002,
                        "{name} symbol {index}"
                    );
                }
            }
        }
    }
    let event_ref: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture("copista-events-ref.json")).unwrap())
            .unwrap();
    for sample in event_ref.as_array().unwrap() {
        let staff = sample["staff"].as_u64().unwrap() as usize;
        let bar = sample["bar"].as_u64().unwrap() as usize;
        let state = BarState {
            staff,
            bar,
            clef: sample["clef"].as_str().unwrap(),
            key: 0,
            spacing: actual_staves[staff].spacing,
        };
        let actual = bar_events(&merged, &readings, &meta, state).unwrap();
        let expected = sample["events"].as_array().unwrap();
        assert_eq!(actual.len(), expected.len(), "staff {staff} bar {bar}");
        for (a, b) in actual.iter().zip(expected) {
            assert!(merged[a.symbol]
                .bounds
                .iter()
                .zip(b["box"].as_array().unwrap())
                .all(|(x, y)| (x - y.as_f64().unwrap()).abs() < 0.16));
            let kind = match a.kind {
                EventKind::Note => "note",
                EventKind::Rest => "rest",
                EventKind::MeasureRest => "mrest",
            };
            assert_eq!(kind, b["kind"].as_str().unwrap());
            assert_eq!(a.note_type, b["typ"].as_str().unwrap());
            assert_eq!(u64::from(a.dots), b["dots"].as_u64().unwrap());
            assert_eq!(u64::from(a.voice), b["voice"].as_u64().unwrap());
            assert_eq!(a.chord, b["chord"].as_bool().unwrap());
            assert_eq!(a.grace, b["grace"].as_str().unwrap());
            assert_eq!(a.tuplet, b["tup"].as_str().unwrap());
            assert_eq!(a.tie, b["tie"].as_bool().unwrap());
            assert_eq!(
                a.accidental.as_deref().unwrap_or(""),
                b["accidental"].as_str().unwrap()
            );
            if a.kind == EventKind::Note {
                assert_eq!(a.step.unwrap().to_string(), b["step"].as_str().unwrap());
                assert_eq!(i64::from(a.octave.unwrap()), b["octave"].as_i64().unwrap());
                assert_eq!(i64::from(a.alter), b["alter"].as_i64().unwrap());
            }
        }
    }
}

fn assert_detections_match(actual: &[Detection], expected: &[serde_json::Value]) {
    assert_eq!(actual.len(), expected.len());
    let mut matched = vec![false; expected.len()];
    for actual in actual {
        let found = expected
            .iter()
            .enumerate()
            .position(|(i, expected)| {
                !matched[i]
                    && actual.class_id == expected["id"].as_u64().unwrap() as usize
                    && (actual.score - expected["score"].as_f64().unwrap() as f32).abs() <= 0.001
                    && actual
                        .bounds
                        .iter()
                        .zip(expected["bounds"].as_array().unwrap())
                        .all(|(a, b)| (a - b.as_f64().unwrap()).abs() <= 0.15)
            })
            .unwrap_or_else(|| panic!("unmatched detection: {actual:?}"));
        matched[found] = true;
    }
}

#[test]
#[ignore = "requires the pinned models and additional real-page references"]
fn additional_real_pages_match_context_readings() {
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").expect("model path"));
    let mut combined_score = ossia_models::copisteria::ScoreAssembly::default();
    for page_name in ["page-1", "page-2", "page-3"] {
        let dir = fixture(page_name);
        let gray = std::fs::read(dir.join("gray.bin")).unwrap();
        let reference: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("reference.json")).unwrap()).unwrap();
        assert_eq!(reference["ink"], false, "fixture requires box layout");
        let width = reference["width"].as_u64().unwrap() as usize;
        let height = reference["height"].as_u64().unwrap() as usize;
        let (detected, size) = SymbolDetector::load(&models)
            .unwrap()
            .detect_page(&gray, width, height)
            .unwrap();
        assert_eq!(
            size,
            reference["detectorSize"].as_u64().unwrap() as usize,
            "{page_name}"
        );
        let meta = ModelMetadata::load(&models).unwrap();
        let mut symbols = merge_detections(&detected, &meta).unwrap();
        let mut staves = box_staves(&symbols, &meta).unwrap();
        fill_box_gaps(&mut symbols, &mut staves, &meta).unwrap();
        snap_box_bars(&mut symbols, &mut staves, &meta).unwrap();
        let unframed = unframe_page(&gray, width, height).unwrap();
        let mask = ink_mask(&unframed, width, height).unwrap();
        let systems =
            build_box_systems(&mut symbols, &mut staves, &mask, &unframed, &meta).unwrap();
        assign_staff(&mut symbols, &staves, &meta).unwrap();
        assert_eq!(
            staves.len(),
            reference["staves"].as_u64().unwrap() as usize,
            "{page_name}"
        );
        assert_eq!(
            systems.len(),
            reference["systems"].as_u64().unwrap() as usize,
            "{page_name}"
        );
        let batch = page_features(&symbols, &staves, &systems, &meta).unwrap();
        let features: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("features.json")).unwrap()).unwrap();
        let items = features["items"].as_array().unwrap();
        let mut used_features = vec![false; items.len()];
        for (row, &index) in batch.symbols.iter().enumerate() {
            let symbol = &symbols[index];
            let found = items
                .iter()
                .enumerate()
                .position(|(i, v)| {
                    !used_features[i]
                        && meta.class(symbol.class_id) == v["cls"].as_str()
                        && symbol
                            .bounds
                            .iter()
                            .zip(v["box"].as_array().unwrap())
                            .all(|(a, b)| (a - b.as_f64().unwrap()).abs() < 0.16)
                        && batch.input.system[row] as i64 == features["sys"][i].as_i64().unwrap()
                        && batch.input.column[row] as i64 == features["col"][i].as_i64().unwrap()
                })
                .unwrap_or_else(|| {
                    let nearby: Vec<_> = items
                        .iter()
                        .enumerate()
                        .filter(|(_, v)| {
                            meta.class(symbol.class_id) == v["cls"].as_str()
                                && symbol
                                    .bounds
                                    .iter()
                                    .zip(v["box"].as_array().unwrap())
                                    .all(|(a, b)| (a - b.as_f64().unwrap()).abs() < 3.0)
                        })
                        .map(|(i, v)| (i, v, &features["sys"][i], &features["col"][i]))
                        .collect();
                    panic!(
                        "{page_name} unmatched feature {:?} sys {} col {} nearby {nearby:?}",
                        symbol.bounds, batch.input.system[row], batch.input.column[row]
                    )
                });
            used_features[found] = true;
            macro_rules! feature {
                ($field:ident, $name:literal, $width:expr) => {
                    for j in 0..$width {
                        let actual = f64::from(batch.input.$field[row * $width + j]);
                        let expected = features[$name][found * $width + j].as_f64().unwrap();
                        assert!((actual - expected).abs() < 0.001,
                            "{page_name} {} {:?} reference {} bar {:?} reference {} element {j}: {actual} != {expected}",
                            $name, symbol.bounds, items[found]["box"], symbols[staves[symbol.staff.unwrap()].bars[symbol.bar.unwrap()]].bounds, items[found]["barBox"]);
                    }
                };
            }
            feature!(family, "fam", 1);
            feature!(class_ids, "cls_ids", 3);
            feature!(class_probabilities, "cls_p", 3);
            feature!(probability, "p", 1);
            feature!(geometry, "geo", 13);
            feature!(staff_position, "staffpos", 1);
            feature!(staff_count, "nstaves", 1);
            feature!(position_value, "pos_v", 1);
            feature!(position_probability, "pos_p", 1);
            feature!(dots, "dots_p", 4);
            feature!(voice, "voice_p", 4);
            feature!(grace, "grace_p", 3);
            feature!(stem, "stem_p", 3);
        }
        let outputs =
            read_context(&mut Evidence::load(&models).unwrap(), &batch, systems.len()).unwrap();
        let readings = interpret_context(&symbols, &outputs, &meta).unwrap();
        combined_score
            .append_page(&symbols, &staves, &systems, &readings, &meta)
            .unwrap();
        let mut score = ossia_models::copisteria::ScoreAssembly::default();
        score
            .append_page(&symbols, &staves, &systems, &readings, &meta)
            .unwrap();
        let first_state = score
            .parts
            .iter()
            .flat_map(|p| &p.measures)
            .flat_map(|m| &m.staves)
            .flatten()
            .next()
            .unwrap();
        assert_eq!(
            first_state.state.time, reference["openingMeter"],
            "{page_name} inferred opening meter"
        );
        if page_name == "page-1" {
            let mut altered_readings = readings.clone();
            let probabilities: Vec<f64> = reference["alternativeMeterProbabilities"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p.as_f64().unwrap())
                .collect();
            for &staff in &systems[0].staves {
                if let Some(symbol) = staves[staff].bars.first() {
                    if let Some(reading) = altered_readings.get_mut(symbol) {
                        reading.time_probabilities.clone_from(&probabilities);
                    }
                }
            }
            let mut altered_score = ossia_models::copisteria::ScoreAssembly::default();
            altered_score
                .append_page(&symbols, &staves, &systems, &altered_readings, &meta)
                .unwrap();
            let chosen = altered_score
                .parts
                .iter()
                .flat_map(|p| &p.measures)
                .flat_map(|m| &m.staves)
                .flatten()
                .next()
                .unwrap();
            assert_eq!(
                chosen.state.time, reference["alternativeMeter"],
                "meter must combine model probability with rhythmic fit"
            );
        }
        let draft = ossia_models::copisteria::write_musicxml_draft(&score).unwrap();
        assert!(draft.contains("<score-partwise version=\"4.0\">"));
        assert!(draft.contains("<note>"));
        if let Some(directory) = std::env::var_os("OSSIA_COPISTERIA_DRAFT_DIR") {
            let page_index = page_name
                .strip_prefix("page-")
                .unwrap()
                .parse::<usize>()
                .unwrap()
                - 1;
            let filename = format!("Rondo-MuzioClementi-original-{page_index}.musicxml");
            std::fs::write(PathBuf::from(directory).join(filename), draft).unwrap();
        }
        let first_page_measures: Vec<_> = score.parts.iter().map(|p| p.measures.len()).collect();
        assert!(first_page_measures.iter().all(|count| *count > 0));
        score
            .append_page(&symbols, &staves, &systems, &readings, &meta)
            .unwrap();
        assert_eq!(score.page_count, 2);
        for (part, first) in score.parts.iter().zip(first_page_measures) {
            assert_eq!(part.measures.len(), first * 2);
            assert!(part.measures[first..]
                .iter()
                .flat_map(|m| &m.staves)
                .flatten()
                .all(|s| s.page == 1));
        }
        assert!(score
            .append_page(&symbols, &staves, &[], &readings, &meta)
            .is_err());
        assert_eq!(score.page_count, 2);
        let part_layout =
            ossia_models::copisteria::plan_parts(&symbols, &staves, &systems, &readings).unwrap();
        let actual_plans: Vec<_> = part_layout.plans.iter().map(|p| &p.staves).collect();
        assert_eq!(
            serde_json::to_value(actual_plans).unwrap(),
            reference["plans"],
            "{page_name} parts"
        );
        assert_eq!(
            serde_json::to_value(part_layout.placements).unwrap(),
            reference["placements"],
            "{page_name} staff alignment"
        );
        for (staff_index, staff) in staves.iter().enumerate() {
            let mut state = ossia_models::copisteria::MeasureState::default();
            for (bar, symbol) in staff.bars.iter().enumerate() {
                state.advance(readings.get(symbol)).unwrap();
                let expected = &reference["measureStates"][staff_index][bar];
                assert_eq!(
                    serde_json::json!({"key": state.key, "time": state.time, "clef": state.clef}),
                    *expected,
                    "{page_name} staff {staff_index} bar {bar}"
                );
                let annotations = ossia_models::copisteria::measure_annotations(
                    &symbols,
                    &readings,
                    staff_index,
                    staff,
                    bar,
                )
                .unwrap();
                let expected_annotations = &reference["measureAnnotations"][staff_index][bar];
                assert_eq!(
                    annotations.left_repeat,
                    expected_annotations["left"] == "repeat_start"
                );
                assert_eq!(
                    serde_json::json!(annotations.right_bar),
                    expected_annotations["right"]
                );
                assert_eq!(
                    annotations.multirest,
                    !expected_annotations["multirest"].is_null()
                );
                assert_eq!(annotations.repeat_bar, expected_annotations["repeatBar"]);
                assert_eq!(annotations.has_meter, expected_annotations["meter"]);
                assert_eq!(
                    serde_json::json!(annotations.end_clef),
                    expected_annotations["endClef"]
                );
                let expected_endings: Vec<_> = expected_annotations["endings"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|e| e[0].as_str().unwrap())
                    .collect();
                assert_eq!(annotations.endings, expected_endings);
                let directions = expected_annotations["directions"].as_array().unwrap();
                assert_eq!(
                    annotations.directions.len(),
                    directions.len(),
                    "{page_name} staff {staff_index} bar {bar}"
                );
                for (direction, expected) in annotations.directions.iter().zip(directions) {
                    assert!((direction.x - expected[0].as_f64().unwrap()).abs() < 0.16);
                    assert_eq!(direction.kind, expected[1]);
                    assert_eq!(direction.value, expected[2]);
                    assert_eq!(serde_json::json!(direction.below), expected[3]);
                }
                let mut events = bar_events(
                    &symbols,
                    &readings,
                    &meta,
                    BarState {
                        staff: staff_index,
                        bar,
                        clef: &state.clef,
                        key: state.key,
                        spacing: staff.spacing,
                    },
                )
                .unwrap();
                let voices = ossia_models::copisteria::assemble_voices(
                    &mut events,
                    &readings,
                    staff.spacing,
                    true,
                    None,
                )
                .unwrap();
                let expected = &reference["measureVoices"][staff_index][bar];
                assert_eq!(
                    voices.items.len(),
                    expected.as_object().unwrap().len(),
                    "{page_name} staff {staff_index} bar {bar}"
                );
                for (voice, items) in voices.items {
                    let target = expected[voice.to_string()].as_array().unwrap();
                    assert_eq!(
                        items.len(),
                        target.len(),
                        "{page_name} staff {staff_index} bar {bar} voice {voice}"
                    );
                    for (item, reference_item) in items.iter().zip(target) {
                        assert_eq!(
                            [*item.duration.numer(), *item.duration.denom()],
                            [
                                reference_item["duration"][0].as_i64().unwrap(),
                                reference_item["duration"][1].as_i64().unwrap()
                            ],
                            "{page_name} staff {staff_index} bar {bar} voice {voice}"
                        );
                        assert_eq!(
                            item.tuplet_mark.unwrap_or(""),
                            reference_item["tupletMark"].as_str().unwrap()
                        );
                        if let Some(i) = item.event {
                            let event = &events[i];
                            assert!(
                                symbols[event.symbol]
                                    .bounds
                                    .iter()
                                    .zip(reference_item["box"].as_array().unwrap())
                                    .all(|(a, b)| (a - b.as_f64().unwrap()).abs() < 0.16),
                                "{page_name} staff {staff_index} bar {bar} voice {voice}"
                            );
                            assert_eq!(event.chord, reference_item["chord"].as_bool().unwrap());
                            assert_eq!(event.tuplet, reference_item["tuplet"].as_str().unwrap());
                            assert_eq!(
                                serde_json::json!(event.marks),
                                reference_item["marks"],
                                "{page_name} staff {staff_index} bar {bar} voice {voice}"
                            );
                        } else {
                            assert_eq!(reference_item["kind"], "gap");
                        }
                    }
                }
            }
        }
        let expected = reference["tokens"].as_array().unwrap();
        assert_eq!(readings.len(), expected.len(), "{page_name}");
        let mut used = vec![false; expected.len()];
        for (index, reading) in readings {
            let symbol = &symbols[index];
            let found = expected
                .iter()
                .enumerate()
                .position(|(i, v)| {
                    !used[i]
                        && meta.class(symbol.class_id) == v["cls"].as_str()
                        && symbol.staff.map(|v| v as i64).unwrap_or(-1)
                            == v["staff"].as_i64().unwrap()
                        && symbol.bar.map(|v| v as i64).unwrap_or(-1) == v["bar"].as_i64().unwrap()
                        && symbol
                            .bounds
                            .iter()
                            .zip(v["box"].as_array().unwrap())
                            .all(|(a, b)| (a - b.as_f64().unwrap()).abs() < 0.16)
                })
                .unwrap_or_else(|| panic!("{page_name} unmatched {symbol:?}"));
            used[found] = true;
            let expected = &expected[found]["reading"];
            assert!(
                (reading.real - expected["real"]["p"].as_f64().unwrap()).abs() < 0.002,
                "{page_name}"
            );
            for (name, head) in reading.heads {
                assert_eq!(head.value, expected[&name]["v"], "{page_name} {name}");
                assert!(
                    (head.probability - expected[&name]["p"].as_f64().unwrap()).abs() < 0.002,
                    "{page_name} {name}, class {:?}, bounds {:?}, actual {}, expected {}",
                    meta.class(symbol.class_id),
                    symbol.bounds,
                    head.probability,
                    expected[&name]["p"]
                );
            }
        }
    }
    assert_eq!(combined_score.page_count, 3);
    assert!(combined_score.parts.iter().all(|part| {
        let pages: std::collections::BTreeSet<_> = part
            .measures
            .iter()
            .flat_map(|measure| &measure.staves)
            .flatten()
            .map(|staff| staff.page)
            .collect();
        pages == std::collections::BTreeSet::from([0, 1, 2])
    }));
}

#[test]
#[ignore = "requires the pinned Copisteria ONNX models"]
fn evidence_runs_on_cpu_with_dynamic_sequence_lengths() {
    let path = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").expect("model path"));
    let mut evidence = Evidence::load(&path).unwrap();
    for n in [3, 17] {
        let input = EvidenceInput {
            family: vec![0; n],
            class_ids: vec![0; n * 3],
            class_probabilities: vec![1.0 / 3.0; n * 3],
            probability: vec![0.5; n],
            geometry: vec![0.0; n * 13],
            staff_position: vec![0; n],
            staff_count: vec![1; n],
            system: vec![0; n],
            column: (0..n as i32).collect(),
            position_value: vec![0; n],
            position_probability: vec![0.5; n],
            dots: vec![0.25; n * 4],
            voice: vec![0.25; n * 4],
            grace: vec![1.0 / 3.0; n * 3],
            stem: vec![1.0 / 3.0; n * 3],
            class_mask: vec![0; n],
            attribute_mask: vec![0; n],
            padding: vec![false; n],
        };
        let output = evidence.infer(input).unwrap();
        assert_eq!(output["cls"].shape, [1, n, 270]);
        assert_eq!(output["onset_beat"].shape, [1, n, 16]);
    }
}

#[test]
fn staff_alignment_uses_clef_when_a_system_has_missing_staves() {
    use ossia_models::copisteria::{plan_parts, BoxStaff, BoxSystem, Head, Reading};
    use std::collections::BTreeMap;
    let staves: Vec<_> = (0..4)
        .map(|i| BoxStaff {
            bars: vec![i],
            spacing: 10.0,
            top: (i * 50) as f64,
            bottom: (i * 50 + 40) as f64,
            left: 0.0,
            right: 100.0,
            line_left: None,
            system: None,
            position: None,
        })
        .collect();
    let systems = vec![
        BoxSystem {
            staves: vec![0, 1, 2],
            columns: vec![],
        },
        BoxSystem {
            staves: vec![3],
            columns: vec![],
        },
    ];
    let readings: BTreeMap<_, _> = ["G2", "C3", "F4", "F4"]
        .iter()
        .enumerate()
        .map(|(i, clef)| {
            let mut heads = BTreeMap::new();
            heads.insert(
                "clef".into(),
                Head {
                    value: serde_json::json!(clef),
                    probability: 1.0,
                },
            );
            (
                i,
                Reading {
                    real: 1.0,
                    heads,
                    time_probabilities: vec![],
                    chord: None,
                    tie: None,
                    onset: None,
                    onset_probability: None,
                    onset_beats: vec![],
                    onset_fractions: vec![],
                    tuplets: vec![],
                },
            )
        })
        .collect();
    let result = plan_parts(&[], &staves, &systems, &readings).unwrap();
    assert_eq!(
        result
            .plans
            .iter()
            .map(|p| p.staves.clone())
            .collect::<Vec<_>>(),
        vec![vec![0], vec![1], vec![2]]
    );
    assert_eq!(result.placements[1], BTreeMap::from([(2, 3)]));
}

#[test]
fn measure_state_preserves_unknown_values_and_rejects_partial_updates() {
    use ossia_models::copisteria::{Head, MeasureState, Reading};
    use std::collections::BTreeMap;
    let mut heads = BTreeMap::new();
    for (name, value) in [
        ("key", serde_json::json!(2)),
        ("time", serde_json::Value::Null),
        ("clef", serde_json::json!("F4")),
    ] {
        heads.insert(
            name.to_string(),
            Head {
                value,
                probability: 1.0,
            },
        );
    }
    let mut reading = Reading {
        real: 1.0,
        heads,
        time_probabilities: vec![],
        chord: None,
        tie: None,
        onset: None,
        onset_probability: None,
        onset_beats: vec![],
        onset_fractions: vec![],
        tuplets: vec![],
    };
    let mut state = MeasureState::default();
    state.advance(Some(&reading)).unwrap();
    assert_eq!(
        state,
        MeasureState {
            key: 2,
            time: "4/4".into(),
            clef: "F4".into()
        }
    );
    reading.heads.remove("clef");
    reading.heads.get_mut("key").unwrap().value = serde_json::json!(-3);
    assert!(state.advance(Some(&reading)).is_err());
    assert_eq!(state.key, 2);
}

#[test]
fn voice_assembly_tracks_chords_gaps_grace_and_tuplets() {
    use ossia_models::copisteria::{assemble_voices, NotatedEvent};
    use std::collections::BTreeMap;
    let note = |symbol, x, chord, grace: &str, tuplet: &str, onset| NotatedEvent {
        symbol,
        x,
        kind: EventKind::Note,
        note_type: "eighth".into(),
        dots: 0,
        voice: 1,
        chord,
        grace: grace.into(),
        tuplet: tuplet.into(),
        step: Some('C'),
        octave: Some(4),
        alter: 0,
        accidental: None,
        tie: false,
        unpitched: false,
        stem: None,
        marks: Vec::new(),
        onset,
        onset_probability: if onset.is_some() { 1.0 } else { 0.0 },
        rhythm_evidence: None,
        copied: false,
    };
    let mut events = vec![
        note(0, 0.0, false, "acc", "none", None),
        note(1, 10.0, false, "none", "3/2", Some(1.0)),
        note(2, 10.1, true, "none", "none", None),
        note(3, 20.0, false, "none", "3/2", None),
        note(4, 30.0, false, "none", "3/2", None),
    ];
    let mut readings = BTreeMap::new();
    // Empty onset distributions model a reading without rhythm evidence.
    for i in 1..5 {
        readings.insert(
            i,
            ossia_models::copisteria::Reading {
                real: 1.0,
                heads: BTreeMap::new(),
                time_probabilities: vec![],
                chord: None,
                tie: None,
                onset: None,
                onset_probability: None,
                onset_beats: vec![],
                onset_fractions: vec![],
                tuplets: vec![],
            },
        );
    }
    let result = assemble_voices(&mut events, &readings, 5.0, true, None).unwrap();
    let voice = &result.items[&1];
    assert_eq!(
        voice.iter().map(|e| e.event).collect::<Vec<_>>(),
        [Some(0), None, Some(1), Some(2), Some(3), Some(4)]
    );
    assert_eq!(voice[0].duration, num_rational::Ratio::from_integer(0));
    assert_eq!(voice[1].duration, num_rational::Ratio::from_integer(1));
    for item in &voice[2..] {
        assert_eq!(item.duration, num_rational::Ratio::new(1, 3));
    }
    assert_eq!(voice[2].tuplet_mark, Some("start"));
    assert_eq!(voice[5].tuplet_mark, Some("stop"));
    assert_eq!(events[2].tuplet, "3/2");
}

#[test]
#[ignore = "requires the pinned models and a prepared real-page reference"]
fn page_recognizer_produces_parseable_draft_musicxml() {
    use ossia_models::copisteria::{write_musicxml_draft, PageRecognizer, ScoreAssembly};
    use quick_xml::{events::Event, Reader};
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").expect("model path"));
    let gray = std::fs::read(fixture("page-1/gray.bin")).unwrap();
    let mut recognizer = PageRecognizer::load(&models).unwrap();
    let page = recognizer.recognize_page(&gray, 593, 792).unwrap();
    assert!(!page.ink_layout);
    assert_eq!(page.readings.len(), 668);
    let mut score = ScoreAssembly::default();
    score
        .append_page(
            &page.symbols,
            &page.staves,
            &page.systems,
            &page.readings,
            recognizer.metadata(),
        )
        .unwrap();
    let xml = write_musicxml_draft(&score).unwrap();
    let mut reader = Reader::from_str(&xml);
    let mut depth = 0usize;
    let mut notes = 0usize;
    loop {
        match reader.read_event().unwrap() {
            Event::Start(e) => {
                depth += 1;
                if e.name().0 == "note" {
                    notes += 1;
                }
            }
            Event::End(_) => depth = depth.checked_sub(1).unwrap(),
            Event::Eof => break,
            _ => {}
        }
    }
    assert_eq!(depth, 0);
    assert!(notes > 200);

    // Replace the opening bar on a second page with a measure-repeat sign.
    // This exercises previous-page event and rhythm evidence retention.
    let staff_index = 0;
    let bar = 0;
    let mut symbols = page.symbols.clone();
    let mut readings = page.readings.clone();
    let source = symbols
        .iter()
        .enumerate()
        .find_map(|(i, symbol)| {
            let class = readings.get(&i)?.heads.get("cls")?.value.as_str()?;
            (symbol.staff == Some(staff_index)
                && symbol.bar == Some(bar)
                && class.starts_with("note_"))
            .then_some(i)
        })
        .unwrap();
    let mut repeat_symbol = symbols[source].clone();
    repeat_symbol.class_id = recognizer.metadata().class_id("mRpt").unwrap();
    let mut repeat_reading = readings[&source].clone();
    repeat_reading.heads.get_mut("cls").unwrap().value = serde_json::json!("mRpt");
    repeat_reading.real = 1.0;
    for (i, symbol) in symbols.iter().enumerate() {
        if symbol.staff == Some(staff_index) && symbol.bar == Some(bar) {
            if let Some(reading) = readings.get_mut(&i) {
                let class = reading.heads["cls"].value.as_str().unwrap();
                if class.starts_with("note_")
                    || class.starts_with("rest_")
                    || class == "mRest"
                    || class == "multiRest"
                {
                    reading.real = 0.0;
                }
            }
        }
    }
    let repeat_id = symbols.len();
    symbols.push(repeat_symbol);
    readings.insert(repeat_id, repeat_reading);
    score
        .append_page(
            &symbols,
            &page.staves,
            &page.systems,
            &readings,
            recognizer.metadata(),
        )
        .unwrap();
    let repeat = score
        .parts
        .iter()
        .flat_map(|p| &p.measures)
        .flat_map(|m| &m.staves)
        .flatten()
        .find(|staff| staff.page == 1 && staff.annotations.repeat_bar)
        .unwrap();
    assert!(!repeat.events.is_empty());
    assert!(repeat
        .events
        .iter()
        .all(|event| event.copied && !event.tie && event.marks.is_empty()));
    assert!(repeat.events.iter().any(|event| event
        .rhythm_evidence
        .as_ref()
        .is_some_and(|e| !e.beats.is_empty())));
}

#[test]
#[ignore = "requires pinned ONNX models and the synthetic ink-layout reference"]
fn ink_staff_candidates_match_reference() {
    use ossia_models::copisteria::{clean_page, ink_staves, ink_staves_from};
    let directory = fixture("ink-synthetic");
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let gray = std::fs::read(directory.join("gray.bin")).unwrap();
    let expected: serde_json::Value =
        serde_json::from_slice(&std::fs::read(directory.join("ink-reference.json")).unwrap())
            .unwrap();
    let mut detector = SymbolDetector::load(&models).unwrap();
    let (detected, _) = detector.detect_page(&gray, 1157, 1637).unwrap();
    let meta = ModelMetadata::load(&models).unwrap();
    let symbols = merge_detections(&detected, &meta).unwrap();
    let page = unframe_page(&gray, 1157, 1637).unwrap();
    let clean = clean_page(&page, 1157, 1637).unwrap();
    let candidates = [
        (
            "raw",
            ink_staves_from(&page, 1157, 1637, &symbols, &meta).unwrap(),
        ),
        (
            "cleaned",
            ink_staves_from(&clean, 1157, 1637, &symbols, &meta).unwrap(),
        ),
        (
            "selected",
            ink_staves(&page, 1157, 1637, &symbols, &meta).unwrap(),
        ),
    ];
    for (name, result) in candidates {
        let actual = result.unwrap();
        let expected = expected[name].as_array().unwrap();
        assert_eq!(actual.len(), expected.len(), "{name}");
        for (staff, reference) in actual.iter().zip(expected) {
            for (value, field) in [
                (staff.top, "top"),
                (staff.bottom, "bottom"),
                (staff.spacing, "spacing"),
                (staff.left, "left"),
                (staff.right, "right"),
            ] {
                assert!(
                    (value - reference[field].as_f64().unwrap()).abs() < 1e-7,
                    "{name} {field}: {value} != {}",
                    reference[field]
                );
            }
            assert_eq!(staff.line_left, reference["lineLeft"].as_f64(), "{name}");
            let bars = reference["bars"].as_array().unwrap();
            assert_eq!(staff.bars.len(), bars.len(), "{name}");
            for (index, expected_box) in staff.bars.iter().zip(bars) {
                assert!(
                    symbols[*index]
                        .bounds
                        .iter()
                        .zip(expected_box.as_array().unwrap())
                        .all(|(a, b)| (a - b.as_f64().unwrap()).abs() < 0.16),
                    "{name}"
                );
            }
        }
    }
    let reference: serde_json::Value =
        serde_json::from_slice(&std::fs::read(directory.join("reference.json")).unwrap()).unwrap();
    assert_eq!(reference["ink"], true);
    let ink_reference: serde_json::Value =
        serde_json::from_slice(&std::fs::read(directory.join("ink-reference.json")).unwrap())
            .unwrap();
    let mut forced_symbols = symbols.clone();
    let mut forced_staves = ink_staves(&page, 1157, 1637, &forced_symbols, &meta)
        .unwrap()
        .unwrap();
    let forced_mask = ink_mask(&page, 1157, 1637).unwrap();
    let cut = ink_reference["forcedX"].as_f64().unwrap();
    ossia_models::copisteria::segment_ink_system_with_cuts(
        &mut forced_symbols,
        &mut forced_staves,
        &[0, 1],
        &forced_mask,
        &meta,
        &[cut],
    )
    .unwrap();
    for (staff, expected) in forced_staves
        .iter()
        .take(2)
        .zip(ink_reference["forcedStaves"].as_array().unwrap())
    {
        let bars = expected["bars"].as_array().unwrap();
        assert_eq!(staff.bars.len(), bars.len(), "forced ink boundaries");
        for (index, expected_box) in staff.bars.iter().zip(bars) {
            assert!(
                forced_symbols[*index]
                    .bounds
                    .iter()
                    .zip(expected_box.as_array().unwrap())
                    .all(|(a, b)| (a - b.as_f64().unwrap()).abs() < 0.16),
                "forced ink measure {:?} vs {}",
                forced_symbols[*index].bounds,
                expected_box
            );
        }
    }
    let mut symbols = symbols;
    let mut staves = ink_staves(&page, 1157, 1637, &symbols, &meta)
        .unwrap()
        .unwrap();
    let mask = ink_mask(&page, 1157, 1637).unwrap();
    let systems =
        ossia_models::copisteria::build_ink_systems(&mut symbols, &mut staves, &mask, &page, &meta)
            .unwrap();
    let expected_systems = reference["layoutSystems"].as_array().unwrap();
    assert_eq!(systems.len(), expected_systems.len());
    for (system, expected) in systems.iter().zip(expected_systems) {
        assert_eq!(serde_json::json!(system.staves), expected["staves"]);
        assert_eq!(serde_json::json!(system.columns), expected["columns"]);
    }
    for (staff, expected) in staves
        .iter()
        .zip(reference["layoutStaves"].as_array().unwrap())
    {
        assert_eq!(
            staff.system,
            expected["system"].as_u64().map(|v| v as usize)
        );
        assert_eq!(
            staff.position,
            expected["position"].as_u64().map(|v| v as usize)
        );
        let bars = expected["bars"].as_array().unwrap();
        assert_eq!(staff.bars.len(), bars.len(), "staff {:?}", staff.top);
        for (index, expected) in staff.bars.iter().zip(bars) {
            assert_eq!(symbols[*index].synthetic, expected["synthetic"]);
            assert!(
                symbols[*index]
                    .bounds
                    .iter()
                    .zip(expected["box"].as_array().unwrap())
                    .all(|(a, b)| (a - b.as_f64().unwrap()).abs() < 0.16),
                "staff {:?}, actual {:?}, expected {}",
                staff.top,
                symbols[*index].bounds,
                expected["box"]
            );
        }
    }
    assign_staff(&mut symbols, &staves, &meta).unwrap();
    let batch = page_features(&symbols, &staves, &systems, &meta).unwrap();
    let outputs =
        read_context(&mut Evidence::load(&models).unwrap(), &batch, systems.len()).unwrap();
    let readings = interpret_context(&symbols, &outputs, &meta).unwrap();
    let expected = reference["tokens"].as_array().unwrap();
    assert_eq!(readings.len(), expected.len());
    let mut used = vec![false; expected.len()];
    for (index, reading) in readings {
        let symbol = &symbols[index];
        let found = expected
            .iter()
            .enumerate()
            .position(|(i, item)| {
                !used[i]
                    && meta.class(symbol.class_id) == item["cls"].as_str()
                    && symbol.staff.map(|v| v as i64).unwrap_or(-1)
                        == item["staff"].as_i64().unwrap()
                    && symbol.bar.map(|v| v as i64).unwrap_or(-1) == item["bar"].as_i64().unwrap()
                    && symbol
                        .bounds
                        .iter()
                        .zip(item["box"].as_array().unwrap())
                        .all(|(a, b)| (a - b.as_f64().unwrap()).abs() < 0.16)
            })
            .unwrap_or_else(|| panic!("unmatched ink token {:?}", symbol.bounds));
        used[found] = true;
        let expected = &expected[found]["reading"];
        assert!((reading.real - expected["real"]["p"].as_f64().unwrap()).abs() < 0.002);
        for (name, head) in reading.heads {
            assert_eq!(
                head.value, expected[&name]["v"],
                "ink {name} {:?}",
                symbol.bounds
            );
            assert!(
                (head.probability - expected[&name]["p"].as_f64().unwrap()).abs() < 0.002,
                "ink {name} {:?}",
                symbol.bounds
            );
        }
    }
}

#[test]
#[ignore = "requires pinned ONNX models and the synthetic ink-layout reference"]
fn page_recognizer_selects_ink_layout() {
    use ossia_models::copisteria::{write_musicxml_draft, PageRecognizer, ScoreAssembly};
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let gray = std::fs::read(fixture("ink-synthetic/gray.bin")).unwrap();
    let mut recognizer = PageRecognizer::load(&models).unwrap();
    let page = recognizer.recognize_page(&gray, 1157, 1637).unwrap();
    assert!(page.ink_layout);
    assert_eq!(page.systems.len(), 3);
    assert_eq!(page.staves.len(), 6);
    assert_eq!(page.readings.len(), 139);
    let mut score = ScoreAssembly::default();
    score
        .append_page(
            &page.symbols,
            &page.staves,
            &page.systems,
            &page.readings,
            recognizer.metadata(),
        )
        .unwrap();
    let xml = write_musicxml_draft(&score).unwrap();
    assert!(xml.contains("<note>"));
    if let Some(path) = std::env::var_os("OSSIA_COPISTERIA_INK_DRAFT") {
        std::fs::write(PathBuf::from(path), xml).unwrap();
    }
}

#[test]
fn missed_bar_revision_requires_overfull_voice_and_ink_stroke() {
    use ossia_models::copisteria::{
        missed_bar_lines, BoxStaff, BoxSystem, Head, InkMask, Reading, Symbol,
    };
    use std::collections::BTreeMap;
    let symbol = |bounds: [f64; 4]| Symbol {
        class_id: 0,
        posterior: vec![],
        probability: 1.0,
        count: 1,
        bounds,
        attributes: BTreeMap::new(),
        attribute_probability: BTreeMap::new(),
        attribute_distribution: BTreeMap::new(),
        staff: Some(0),
        bar: Some(0),
        synthetic: false,
    };
    let mut symbols = vec![symbol([0.0, 10.0, 100.0, 30.0])];
    for x in [10.0, 20.0, 70.0, 80.0] {
        symbols.push(symbol([x, 18.0, x + 2.0, 22.0]));
    }
    let reading = |values: Vec<(&str, serde_json::Value)>| Reading {
        real: 1.0,
        heads: values
            .into_iter()
            .map(|(key, value)| {
                (
                    key.to_owned(),
                    Head {
                        value,
                        probability: 1.0,
                    },
                )
            })
            .collect(),
        time_probabilities: vec![],
        chord: None,
        tie: None,
        onset: None,
        onset_probability: None,
        onset_beats: vec![],
        onset_fractions: vec![],
        tuplets: vec![],
    };
    let mut readings = BTreeMap::from([(
        0,
        reading(vec![
            ("time", serde_json::json!("2/4")),
            ("cls", serde_json::json!("measure")),
        ]),
    )]);
    for i in 1..5 {
        readings.insert(
            i,
            reading(vec![
                ("cls", serde_json::json!("note_quarter")),
                ("dots", serde_json::json!(0)),
                ("voice", serde_json::json!(1)),
                ("grace", serde_json::json!("none")),
                ("tup", serde_json::json!("none")),
            ]),
        );
    }
    let staff = BoxStaff {
        bars: vec![0],
        spacing: 5.0,
        top: 10.0,
        bottom: 30.0,
        left: 0.0,
        right: 100.0,
        line_left: None,
        system: Some(0),
        position: Some(0),
    };
    let systems = [BoxSystem {
        staves: vec![0],
        columns: vec![vec![0]],
    }];
    let mut mask = InkMask {
        data: vec![0; 100 * 40],
        width: 100,
        height: 40,
    };
    for y in 11..29 {
        mask.data[y * 100 + 50] = 1;
    }
    assert_eq!(
        missed_bar_lines(
            &symbols,
            std::slice::from_ref(&staff),
            &systems,
            &readings,
            &mask
        )
        .unwrap(),
        BTreeMap::from([(0, vec![50.0])])
    );
    mask.data.fill(0);
    assert!(
        missed_bar_lines(&symbols, &[staff], &systems, &readings, &mask)
            .unwrap()
            .is_empty()
    );
}

#[test]
#[ignore = "requires pinned ONNX models and the original photo references"]
fn automatic_recognizer_processes_all_original_pages() {
    use ossia_models::copisteria::{write_musicxml_draft, PageRecognizer, ScoreAssembly};
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let mut recognizer = PageRecognizer::load(&models).unwrap();
    let mut combined = ScoreAssembly::default();
    for number in 1..=3 {
        let directory = fixture(&format!("page-{number}"));
        let gray = std::fs::read(directory.join("gray.bin")).unwrap();
        let reference: serde_json::Value =
            serde_json::from_slice(&std::fs::read(directory.join("reference.json")).unwrap())
                .unwrap();
        let page = recognizer
            .recognize_page(
                &gray,
                reference["width"].as_u64().unwrap() as usize,
                reference["height"].as_u64().unwrap() as usize,
            )
            .unwrap();
        assert_eq!(page.ink_layout, reference["ink"]);
        assert_eq!(
            page.readings.len(),
            reference["tokens"].as_array().unwrap().len()
        );
        combined
            .append_page(
                &page.symbols,
                &page.staves,
                &page.systems,
                &page.readings,
                recognizer.metadata(),
            )
            .unwrap();
        let mut single = ScoreAssembly::default();
        single
            .append_page(
                &page.symbols,
                &page.staves,
                &page.systems,
                &page.readings,
                recognizer.metadata(),
            )
            .unwrap();
        let xml = write_musicxml_draft(&single).unwrap();
        if let Some(directory) = std::env::var_os("OSSIA_COPISTERIA_DRAFT_DIR") {
            std::fs::write(
                PathBuf::from(directory).join(format!(
                    "Rondo-MuzioClementi-original-{}.musicxml",
                    number - 1
                )),
                xml,
            )
            .unwrap();
        }
    }
    assert_eq!(combined.page_count, 3);
    assert!(combined.parts.iter().all(|part| {
        let pages: std::collections::BTreeSet<_> = part
            .measures
            .iter()
            .flat_map(|measure| &measure.staves)
            .flatten()
            .map(|staff| staff.page)
            .collect();
        pages == std::collections::BTreeSet::from([0, 1, 2])
    }));
    let xml = write_musicxml_draft(&combined).unwrap();
    assert!(xml.contains("<score-partwise version=\"4.0\">"));
}
